# Hybridge

Hybridge relays chat between one Hypixel guild and one Discord server, so that members on either side can talk to each other.

## Sides

**Guild**:
A guild on the Hypixel Minecraft server. In this project, "guild" always means the Hypixel side.
_Avoid_: Using "guild" for the Discord side, even where Discord itself calls a server a guild

**Discord server**:
The Discord community that the guild uses. It contains the channels that the bridge relays to. The bot can be in more servers than this one. The bridge's server is the one that the variable `HYBRIDGE__DISCORD__SERVER` names, which always wins. Without the variable, it is the one where `/config` first opened, and the bridge keeps it in the database. Before that, a guild channel from a variable names it. The bridge refuses `/config`, slash commands, and buttons from any other server, and gives it no suggestions. Only the bridge's server has the slash commands. Before the bridge knows its server, every server that the bot is in has them, so that any server can run the first `/config`. Slash commands and buttons in a DM still work. When an admin presses Move to another server on the Bridge page, the bridge forgets the server with its channel and role settings, and the next `/config` in any server makes that server the bridge's server.
_Avoid_: Guild, Discord guild

**Left server**:
The bridge's Discord server after the bot was removed from it, until the bot is back or another server takes over. The bridge keeps the server and its settings, also across a restart. No post, DM, edit, reaction, role job, or member search leaves the core meanwhile, the relay is off, and alerts and audit entries go to the log only. Without the variable, every other server that the bot is in gets the slash commands, but only `/config` works there: the first one that opens clears the old server's settings and makes its server the bridge's server. Discord names the bot's servers at each new connection, so the bridge also learns of a removal while it was offline. A server with an outage is still among them. In the code, it is `left_server`.
_Avoid_: Forgotten server, removed server

**Bot access**:
What the bot may do on the bridge's Discord server: the channels where it can view and post, Manage Roles and Manage Nicknames, the permissions in each bridge channel that `ChannelPermission` lists (Manage Webhooks, Embed Links, Add Reactions, Read Message History, and Attach Files), and the synced roles above the bot's role. The Discord adapter sends the access of a server after each change there. The access of another server changes nothing. Until the adapter tells, everything counts as allowed. On a left server, nothing does. After that, a channel that the access does not list was deleted.
_Avoid_: Bot permissions

**Bot reach**:
What Discord lets the bot change on the bridge's server: a role that exists and is below the bot's highest role, and the nickname of a member who does not own the server, has only roles below the bot's highest role, and was not refused a rename since the start. Until the adapter tells the bot's access, the renames wait for it. Every role sync leaves the core through the bot reach, which takes out what Discord would refuse, so a feature that changes roles or nicknames needs no check of its own. The core cannot see a member's roles, so each rename comes with the roles that keep a member's nickname: the roles at or above the bot's highest role, and the nickname exempt roles, except for a rename that the nickname preview listed. The Discord adapter leaves the nickname of a member who has one of them after the role changes as it is. A removal that the bot cannot make yet keeps waiting where the bridge kept it. A synced role that was deleted shows as a problem on the panel, and role sync leaves it out. In the code, it is a `BotReach`.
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
The Minecraft account that the bridge logs in with to read and write guild chat and officer chat. It is a member of the guild. In running text, "bot" also works where the Minecraft side is clear. Its standing is where Hypixel last showed it: in a guild and able to speak, muted, or outside a guild. Only the member list shows whether the account is in a guild: the list puts it in one, and Hypixel's refusal of `/g members` puts it outside. After a login the standing is not known until the member list answers, and in that time the bridge runs no `/g accept`, because Hypixel reads it as a join request inside a guild and as an invitation outside one. The online line, "Bridge is online." in guild chat after each login, tells the guild that the bridge is back and shows whether the account can speak: Hypixel's mute refusal shows the account as muted. The first online line after an update names the new version, as the online notice does. A refusal of a repeated message shows nothing, and a refusal because the account is not in a guild makes the bridge read the member list. A mute can end without a line in chat, so while the account is muted, the bridge writes the online line again every 5 minutes. While the account is outside a guild, the bridge reads the member list every 5 minutes. When Hypixel tells the bridge account that it left its guild, was kicked from it, or that the guild was disbanded, the bridge holds the account as outside a guild at once and alerts admins. The alert quotes Hypixel's line, and a kick's reason in it shows as typed, with no formatting or mention. Guild chat with the same words changes nothing.
_Avoid_: Alt

**Keepalive**:
The packet that Hypixel sends each second to the bridge account's Minecraft client. From the first keepalive after a connect, 30 seconds without one make the bridge alert admins and start a new Minecraft session, because a dropped connection can stay open without carrying anything. If the client then neither disconnects nor connects within 2 minutes, the bridge stops, so the container runtime starts it again.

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
A change in the guild that Hypixel announces in chat. Examples are a member who joins, leaves, logs in, logs out, is kicked, promoted, demoted, muted, or gifted a rank. A guild level-up and a completed guild quest tier are guild notifications too.
_Avoid_: Guild activity, guild event (events are SkyBlock events, such as the Spooky Festival), guild log

**Login notice**:
The guild notification of a member who logs in or out, as the bridge posts it on Discord. It is a line in small text. Its own setting has four choices. Grouped, the default, gathers the notices in one post, the login group. Latest only posts each notice, and a member's new login notice deletes their previous one from the last hour. All posts each notice, and Off posts none. The bridge finds a member's previous notice by their UUID, and forgets it on a restart. A single notice has a green or red bar, and Discord shows its time.
_Avoid_: Join message, leave message (a join or a leave is of the guild), online notice

**Login group**:
One card without a color bar that holds up to 20 login notices, one line for each member with the time first. A new notice goes into it by an edit, which does not mark the channel unread, and replaces the member's earlier line. A player without a UUID gets the blank mark in the head's place and keeps every line. The group takes notices while it is the newest message in the notification channel, for up to an hour after its first notice, because Discord limits the edits of older messages. Any other message there ends it, and so do the 21st member, the deletion of its message, a lost connection to Discord, during which the bridge misses messages, a lost access of the bot to the channel, and a restart. The next notice then starts a new group. An ended group still gets the heads of its lines. In the code, the groups are the `GroupedNotices`, and a line is a `GroupLine`.
_Avoid_: Digest, summary

**Officer**:
A guild member whose guild rank gives access to officer chat. On Discord, a member with a role from the officer roles, who can run the moderation commands that admins leave on for that role and use the guild pages of `/config`.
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
A setting that takes one of a fixed list of choices, such as the chat look, the link format, and login notices. Each choice has a word for a variable and the store, which must match exactly, a short name for the panel, the audit entry, and the change history, and a label in the panel's menu. In the code, a choice is a `Choice`, one row in its setting's table.
_Avoid_: Enum setting, option

**Switch**:
A setting that is on or off, such as Auto-accept, Welcome, or Nickname sync. A setting that belongs to a switch, such as the welcome message, the minimum level, or the nickname exceptions, only matters while the switch is on. Its page draws it right under the switch, with ↳ before its title and the switch's name at the start of its line. The welcome message also hides while its switch is off, whether the panel or a variable sets either one. The nickname exceptions and the minimum level stay shown, because nickname sync and auto-accept act as soon as they turn on. The settings of the chat look belong to that pick-one setting in the same way, and each hides under a look that it does not apply to. The chat look has a page of its own, so their lines leave its name out. `Key::belongs` names the switch of each such setting, and when it applies. For the chat look, the shape of a post, which the look and its settings make, says which settings apply.
_Avoid_: Feature flag

**Kept state**:
What the bridge keeps in its database across a restart, other than the config: for example links, bans, last seen times, and pending approvals. It has one part for each table. The bridge loads all of it at the start, and after a change it writes the changed part whole. Last seen times, the SkyBlock levels of automatic ranks, and the names of the player directory are the exceptions: each table has a row for each guild member or more, so a save writes only the rows that changed and deletes only the rows that went. The guild experience of each day is one more, with a row for each member and day: the bridge never loads it, and each read of the guild data saves every member's days. At each save, the store drops the rows older than 365 days.
_Avoid_: Restored state, persisted state, saved data

**Page**:
One screen of the `/config` panel, such as Channels or MOTD. The first page, the overview, shows the bridge's status and a section for each of four topic pages: Members, Chat, Staff, and Bridge. A topic page holds a section for each of its sub-pages, and a sub-page can have sub-pages of its own, such as Role sync under Members with Rank roles and Nicknames. The Bridge page has no sub-pages: it shows the bridge account, the Hypixel API key, Move to another server, and the recent changes. The Channels page under Chat holds the guild, officer, log, and guild notifications channels. Each section that opens a page, and the title of each topic page, starts with the page's page mark. Each page other than the overview has a Back button to the page above it. While a page shows a view inside it, such as the member card or the purge list, its Back button leads back to the page instead, and the page shows no Reset to defaults, because the view shows none of its settings. While the kicks of a purge run, the Back button still leads to the page above, because the kicks go on after the panel leaves the page. Only admins use the settings pages. Officers use the guild pages, such as the MOTD page, and see only the topics and sections of the pages that they can use. In the code, a page is an `Area`, its `Page` describes it, and `pages!` names the page above each one.
_Avoid_: Tab, screen

**View state**:
What one open panel keeps about the page that it shows: the page of a long list, a search, the member card, a preview, the purge list, the role picked on the Permissions page, the rules that the Automatic ranks page edits, or a MOTD form or schedule that waits for its Save or Confirm. Opening a page starts its view state fresh, and closing the panel forgets it, so a second panel on the same page neither sees nor changes the first panel's. In the code, it is a `PageView`.
_Avoid_: Page state, session

**Overview**:
The first page of the `/config` panel. While the bridge account is in a guild whose name the shown guild holds, the overview's title is the guild's name, with one small line under it: Hybridge settings, the guild's level, the guild's members out of Hypixel's limit of 125, how many are online, and the date when the guild was created. The level and the date come from the guild info, the counts from the member list, and the name from any read that shows it, so each part shows once its read came. Otherwise the title is Hybridge settings. The Discord server's icon shows beside the title, and while the server has no icon, nothing does. Under the title come the setup checklist or the status lines, for an admin the Recommended list, the problems under a NEEDS ATTENTION heading, a section for each topic page, and one small line with the version of Hybridge and, for an admin, the last change. Each read of the member list updates the title on an open overview. The status card keeps its own title.
_Avoid_: Home page, dashboard

**Setup checklist**:
The steps of a first run at the top of the overview, each with a setup mark. Three are required: the bridge account logged in, the bridge account in a guild, with the guild's name and the account's rank from the member list, and the guild channel set where Discord says that the bot can view and post. An admin's panel has a shortcut right under each open step that has one. While the bridge account is not logged in, it has a Log in button there. While the account is not in a guild, a small line names the `/g invite` command for it, with the account's name once it is logged in. Until the guild channel step is done, it has the guild channel menu of the Channels page, and a pick there changes the setting as it does on that page. The panel is a public message, so a press answers an admin with the Microsoft login link and its code in a reply that only that admin sees. When the bridge account logs in, each such reply from the last 15 minutes turns green and names the account. When the login fails, the code expires, or the bridge stops, it says to press Log in again, and the button comes back with the next code. Once the required steps are done, the overview shows only the bridge's status.
_Avoid_: Wizard, onboarding, setup guide

**Recommended list**:
The settings that the bridge works without but that an admin usually wants, under the setup checklist or the status lines of an admin's overview: the log channel, the officer channel, the officer roles, the admin roles, and the Hypixel API key, each with a setup mark, and a count of those that are set. A row of buttons under the list has one button for each item that is still open, and the button opens the page where the item is set. An item is handled once it is set or once an admin pressed its button, and a handled item has no button. The bridge keeps the pressed items across a restart. Reset to defaults and Move to another server forget the presses of the items whose settings they clear, so those buttons show again. Once each item is handled, the list goes away. In the code, an item is a `Recommended`.
_Avoid_: Optional steps

**Login code**:
The code from Microsoft that logs in the bridge account, with its link. The log channel, an admin's reply to Log in, and the container log show it, and the traces and the exported logs never do. A code that nobody uses expires after 15 minutes. That is no failure: the bridge asks for a new code at once, without the wait that grows after each failed login, and the log channel gets a notice that a new code follows instead of a problem alert.
_Avoid_: Device code, OTC

**Setup mark**:
The mark before each step of the setup checklist and each item of the Recommended list: done, to do, or next, which only the first required step that is not done gets. The three setup marks are named `setup_done`, `setup_todo`, and `setup_next`. Until a setup mark exists, the checklist shows ✅ for done and ⬜ for to do and next.
_Avoid_: Icon, checkbox

**Disabled feature**:
A feature that the bridge does not run because it lacks a permission: on Discord, a channel that the bot cannot view and post in or that was deleted, or Manage Roles, Manage Nicknames, Manage Webhooks, Embed Links, or Attach Files; in the game, a guild permission of the bridge account's rank that a feature which runs on its own needs, such as auto-accept, the waitlist offers, automatic ranks, or the kick of a banned player, or Modify Guild MOTD for MOTD changes. The bridge reads its rank's permissions with `/g mypermissions` as soon as the member list shows the account in a guild after a login or after the account's own join, and on Check again. A permission that the read does not list disables its features before anything fails, and a read that lists it ends that. A refusal from Hypixel disables the feature too, also a refusal of a command that an officer runs, such as /kick, since the bridge account's rank lacks the permission either way. Admins can still set the feature up. Its page and the overview name the permission. A Discord feature starts once the bot has the permission, which the bridge learns from each change on the Discord server. A game feature tries again a day after the refusal or the read, at once on Check again on its page, and when the bridge account's rank changes. A command that an officer runs once, such as /kick, still runs when an officer asks for it and answers with Hypixel's refusal, but its button on the member card greys out. MOTD changes are the exception: while they are off, the MOTD page greys out its Set or Edit button and its Schedule button, and the overview names them only while a MOTD is scheduled.
_Avoid_: Warning, broken feature, missing permission alert

**Rank picker**:
The guild's ranks on a page, for an admin to choose from: the protected ranks, the rank roles, a rank ceiling, or the ranks of the rank rules. It lists the guild's ranks in their order, highest first, then each chosen rank that the guild does not have. It matches a rank in any case, as Hypixel does, and shows the guild's spelling. The pickers of a rank ceiling and the rank rules offer only the ranks in the rank reach. The pickers of the protected ranks and the rank roles offer every rank, so admins can protect a rank before the bridge account can kick anyone. Until the bridge reads the member list, a note says that the ranks are on their way, or, while the bridge is not connected to Hypixel, that they show once it is.
_Avoid_: Rank selector, rank menu

**MOTD**:
The guild's message of the day: up to 9 lines that Hypixel shows to guild members when they log in. Officers edit it on the MOTD page. MOTD changes, from the page or from a scheduled MOTD, are a disabled feature while the bridge account's rank lacks the Modify Guild MOTD permission.
_Avoid_: Welcome message (the line for a player who joins), guild description

**Scheduled MOTD**:
A MOTD that the bridge writes at a start time that an officer sets on the MOTD page. At the optional end time, the bridge writes the MOTD from before again, unless someone changed the MOTD in the game in between. There is one schedule at a time. While MOTD changes are off, a start or an end that comes due waits until they are on again, and Hypixel's refusal of the permission leaves the schedule waiting too. A start that waits so gets one post to officers, which says that the MOTD didn't start and why, also for a schedule without an end. A schedule whose end passes before it starts ends, and officers hear why.
_Avoid_: Timed MOTD, MOTD event

**Member list**:
The guild's members and their ranks, which the bridge reads in the game with `/g members`. The bridge holds each member by UUID: a listed name that the player directory does not know yet waits as pending until the directory answers, or until the next list when the directory finds no UUID for the name. A pending name whose lookup has not answered or failed can be any member's, so the membership of a player whom the list does not show is not known yet while such a name is left. A name that Mojang gives no player is an old name of a member who renamed and has not logged in since, so it holds nothing. A failed lookup goes again with the next list, and a waitlist that holds a free slot for such a name asks for a new list at its hourly check. The bridge reads the list after each login and at once after the bridge account's own join, because the list shows whether the account is in a guild. Until the list shows that, a read that fails goes again a minute later. A list whose names do not add up to its total, or whose online dots do not add up to its online count, fails too: a line that Hypixel changed or that the framing dropped would look like a guild without those members, so the old list stays, and the bridge logs the answer's lines once until a whole list comes. While role sync or auto-link is on, the bridge also reads the list every 6 hours. It also reads the list when a feature needs a fresh one, and when the Members topic or the Members page opens more than a minute after the last read, with one read at a time. The Members page shows the last list at once and redraws when the new one comes. Only before the first list does it say that it reads the member list from Hypixel. While the bridge has no list and can't read one, because the bridge account is not logged in, not connected to Hypixel, or not in a guild, the sections of the Member list, Purge, Automatic ranks, and Rank roles pages grey out their buttons and say what the bridge needs, such as "Needs the bridge account in a guild", and /config with the page's name or the button of an older panel refuses with the same reason. A page that was open already says the same in place of the list or the ranks. A bridge that read a list before keeps those pages open with the last list. While the bridge account is outside a guild, Hypixel refuses the list, so the bridge reads it on its own every 5 minutes, to see when the account joins one. Joins, leaves, kicks, and rank changes update it between reads. The list also gives the guild's name, how many members it has, and how many are online, which the overview shows.
_Avoid_: Roster

**Membership**:
Whether a player is in the guild, as the member list shows it: in, outside, or not known yet. Before the first list it is not known yet for every player. After it, a player whom the list shows is in. A player whom it does not show is outside once no pending name whose lookup has not answered or failed is left, or after a guild notification shows them leave, or once Mojang gave the player's name after the list was read, because that answer would have named a pending name of the player. Otherwise it is not known yet. Each feature decides what not known yet means for it: a linked member keeps their roles, the waitlist makes no offer and asks for a new list, a ban asks the officer whether to kick, an officer action on a member checks the rank limit, a last seen time stays, and an anniversary waits. In the code, the member list answers it as a `Membership`.
_Avoid_: Listed, in the list (for the answer about one player)

**Guild info**:
Hypixel's answer to `/g info`: the guild's name, when it was created, its members out of the limit, its guild experience and level, and its experience of the last 7 days. The bridge reads it once after each login and after the bridge account's own join, as soon as the member list shows the account in a guild, because Hypixel refuses it outside one. Each read of it, also a member's /guildinfo and the waitlist's read of the free slots, gives the shown guild its name, its level, and the date when the guild was created.
_Avoid_: Guild data (that is the Hypixel API's), guild stats

**Shown guild**:
What Hypixel last showed about the bridge account's guild: its name, how many members it has, how many are online, its level, and the date when it was created. Each read that shows one of them replaces it: the member list, the online list, the guild info, and the account's own join line, which names the guild. A read that does not show a fact leaves the last one. The account's own join forgets the earlier guild's facts, as they would be wrong now, so the new guild shows only what Hypixel showed about it. A leave or a kick forgets nothing, but while Hypixel shows the account outside a guild, the overview, the setup checklist, and the Bridge page name no guild. After a login or a join, the reads that Hypixel refuses outside a guild, the guild info and the rank's permissions, wait until the member list shows the account in one. The overview, the setup checklist, the Bridge page, /leave, and the waitlist offers all take the guild's name from it. In the code, `ShownGuild` keeps it.

**Last seen**:
The last time that a guild member was in the game, as the bridge saw it: in a login or logout, or with an online dot in the member list. A line in guild chat or officer chat shows its author online but sets no time, because chat comes often. A member who leaves the guild loses the time. A member list saves its times once, after the player directory has found its online names. Officers see it on the Members page. The bridge keeps it by the member's UUID, so a new name keeps it.
_Avoid_: Last online, last active, activity

**Downtime**:
A time when the bridge was not running, so it saw no login or logout. It starts with a stop that the bridge saw, and ends at the next start. While it runs, the bridge saves every 5 minutes when it was last alive, so after a crash or a kill the downtime starts at that time. A downtime that starts with an unexpected stop makes the next start post an alert with the time that the bridge was last alive. The bridge keeps each downtime that ended after the oldest last seen time. The last seen stay condition counts only the time that the bridge ran, so a member who played while the bridge was offline is not on the purge list for it, and the purge list says how many members it leaves out because of downtime.

**Unexpected stop**:
An end of the bridge that the bridge did not see, such as a crash, a kill, or a bridge that was stuck, so it posted no stopping alert. Its downtime starts when the bridge was last alive, and the next start posts an alert in the log channel with that time. A stop that the bridge saw, by a signal or because a part of the bridge failed, posts the stopping alert instead, which names the failed part. In the code, such a downtime has `clean_stop` false.
_Avoid_: Crash (a kill or a stuck bridge is one too)

**Player directory**:
The one place in the bridge that turns a player's name into a UUID, and a UUID into a name. Everything else in the bridge keeps, matches, and stores a player by UUID only: a name from a chat line, the member list, or a command goes through the player directory first, and the bridge shows the name that the directory gives. A command for a player whom the directory does not know waits for its answer. The directory keeps the latest name that Mojang gave for each UUID, also across a restart, so a page or card shows a stored player at once with the newest known name. For a name to UUID, it trusts a Mojang answer for 14 days, and a guild member's name for as long as the member has a last seen time. A UUID without a known name shows as the UUID until Mojang names it. It sends Mojang no more than 5 requests in 5 seconds. The names that nobody waits for, such as those of the member list, go up to 10 in one request. When Mojang throttles a request, the directory pauses its requests for the time in Retry-After, or for 60 seconds without it, and then sends that request first. A request that nobody waits for goes back behind the requests that somebody waits for.
_Avoid_: Name cache, UUID cache, resolver

**Shown name**:
The name that the player directory gives for a player's UUID, or the UUID itself until Mojang names it, as the bridge shows it. A member list name that waits for the directory shows as listed. It is for display only and never keys or matches a player. Discord text, such as a card, a page, or an audit entry, shows it with its Markdown escaped, so an underscore in a name does not start italics. Plain text shows it as it is: a webhook's username, a menu option, a form's title, a nickname, a line in the game, and a command to Hypixel. In the code, a shown name is a `ShownName`, which `shown_name` and `link_name` give, as does each member of the member list. A shown name is one kind of outside text.
_Avoid_: Player label, name text

**Outside text**:
Text that the bridge did not write: a player's name, a guild's name, a guild rank, a reply from Hypixel, or what a member or an officer typed, such as a command, a reason, or a MOTD line. Discord text shows it with its Markdown, mentions, and masked links escaped, so it shows as written and cannot format the card around it. A code span and plain text, such as a line in the game, a webhook's username, or a menu option, show it as it is. In the code, outside text is an `OutsideText`, a `ShownName`, or a `Rank`.
_Avoid_: Untrusted text, user input

**Guild experience**:
The experience that a guild member earns for the guild by playing on Hypixel. The Hypixel API keeps each member's guild experience for the last 7 days, officers see it on the Members page and the member card, and everyone sees it with /top week and /member. Each read of the guild data saves each member's experience of each day, by the date as Hypixel gives it, and a later read overwrites a day that changed, because today's experience still grows. Each save drops the days older than 365 days. A member's days stay after the member left the guild, because members sometimes leave for a short time and come back. Nothing reads the days before the last 7 yet. In the code, a member's experience of one day is an `ExperienceDay`, and the date of a day is a `Day`.
_Avoid_: GEXP, GXP

**Guild data**:
The guild's data from the Hypixel API: its members by UUID, with each member's join date and guild experience, and its ranks. The bridge reads it when the Members, Purge, or Automatic ranks page opens, for /top week, for the daily run of automatic ranks, and once the last read is more than 24 hours old, also when no page opens and automatic ranks are off. It reads on no other timer, because Hypixel's API policy allows guild activity tracking only at a slow rate. The read a day after the last one waits until the member list shows the bridge account in a guild, and it reads no member list. The bridge keeps the time of the last read across a restart, so a restart causes no extra read. A page that opens within an hour of the last read, or a /top week in that hour, shows that read's answer, which counts as no new read. The Purge and Automatic ranks pages and the daily run read a fresh member list with it. The guild data keeps the time of its read, and it stays until the next good read, except that a leave or kick removes the member. After a failed read, the Members and Automatic ranks pages and /top week show the last good read with a note of its age, the daily run of automatic ranks takes it while it is less than a day old, and Purge refuses it. For 5 minutes after a failed read, /top week answers from what the bridge has and sends no new read. An answer that shows the bridge account in no guild is a read like any other, and the pages that read the guild data say so. Without a Hypixel API key, the bridge has no guild data.
_Avoid_: Guild API data, guild info (that is the answer to `/g info`)

**Member facts**:
What the bridge knows about one guild member, gathered in one place: the rank from the member list, the last seen time, the link, the inactivity notice, the guild experience from the guild data, and the join date. The Members page, the member card, /member, Purge, and automatic ranks all read them, so a fact means the same on each. Days in the guild count from the join date that the bridge keeps, for the new member protection of Purge as for a days rule of automatic ranks. While the guild data is not ready, each of them says so in the same words.
_Avoid_: Member info, member data, member profile

**Member card**:
What the Members page of the panel turns into when an officer picks one guild member, with its menu or with Find a member, in the same panel message. Everyone in the channel sees it, as they see the panel. It shows the member's head, rank, last seen, link, inactivity notice, and ban. A member whom the bridge never saw online shows no last seen text. The card follows the member's UUID, so a pick of a member whom the player directory has not named yet opens no card, and the bridge says so privately. Its buttons run the commands for that member, such as /promote, /mute, /kick, and /ban, with the same checks, and a button that needs more opens a form first. Each button has an emoji. A button that can't work is grey, and a line under the buttons says why: the viewer's roles don't give the command's level, with Manage Server counting for nothing; the bridge account's rank lacks the guild permission, such as Change ranks for Promote, Demote, and Set rank, Mute Members for Mute and Unmute, or Kick Members for Kick, by the same state that disables a feature; or the member is the Guild Master or at or above the bridge account's rank. When a guild permission is missing, the line says who can grant it and has a Check again button, as a page with a game permission notice does, which tries every permission that the grey buttons need again at once and reads them. Ban only records Hybridge's own ban, so only the viewer's roles turn it grey. The answer to an action, such as Hypixel's reply, a refusal, or a wait for approval, shows as one line at the bottom of the card, in place of a private message, and the audit entry is the same as for the command. A kick asks on the card too, with Confirm and Cancel, and Confirm opens the form for the player's name. The page's Back button leads from the card to the member list, on the page and with the search results that the viewer left.
_Avoid_: Member panel, profile (a profile is a SkyBlock save)

**Inactivity notice**:
A linked member's note to the officers that they are away from the game until an end, with an optional reason. The member sets it with /inactivity and ends it early with /back, and officers can remove it. The officer channel shows each one, and the Members page marks the member as away. Admins set the longest notice.
_Avoid_: Absence, leave, away status

**Anniversary**:
The day, in UTC, each full year after a guild member joined the guild. The bridge posts a card in the guild channel and a line in guild chat, such as "Steve joined the guild 1 year ago today." It keeps each member's join date by UUID, from the join line and from the guild data. Only a member whom the member list shows gets one, so after a start the bridge waits for the first list. A member who left or was kicked gets no anniversary, also when the guild data was read before the leave. A member who joined on 29 February has the anniversary on 28 February in other years.
_Avoid_: Birthday, milestone, jubilee

**Departure**:
A leave or a kick of a guild member, as the bridge saw it in the guild notification. The bridge keeps every departure by UUID with the time, and for a kick who kicked and, from Discord, the reason. It keeps a kicker in the game by UUID too, and shows a kick without a kicker when the player directory finds no UUID for the kicker's name. The join request of a returning player shows them. The bridge knows no departure from before it started to keep them.
_Avoid_: Exit, leave record, kick log

**Hypixel news**:
A card in the guild channel and a line in guild chat about Hypixel itself: each new incident or incident update on Hypixel's status page, and each new SkyBlock version. The bridge reads both every 5 minutes without the API key. The first read of the status page after a start only remembers its updates, so a restart posts no old one. The bridge keeps the last SkyBlock version, and it posts a new one only when Hypixel changed it less than a day ago. So a version that came shortly before a start still posts, and an older one, such as from a long stop or while the setting was off, is only kept. Each has its own setting, on by default.
_Avoid_: Alert (an alert is for staff in the log channel), announcement, notice

**Change history**:
The record of each change made on the `/config` panel: a setting, a role's command permissions or rank ceiling, or the rank rules. It holds who changed what, from what, to what, and when.
_Avoid_: Settings log

## Delivery and status

**Send queue**:
The Discord messages that wait, in order, to go into the game from the bridge account. After a line in guild chat or officer chat, the next line waits until Hypixel shows the line back or rejects it, for at most 3 seconds. A Discord message whose line gets neither answer, or whose line was on its way when the connection to Hypixel was lost, fails as a rejected one does: it gets the error mark, and its later parts never go. A line that Hypixel refuses for speed, as sent too fast, as too many commands, or as spam, goes again first, once, and a second refusal fails it. A line in guild chat or officer chat that did not go out within 15 seconds after it was written never goes, and its Discord message gets the error mark. A guild command, or a read that someone waits for, fails after the same 15 seconds: it says that the bridge is not connected to Hypixel while the connection is down, and that the bridge took too long otherwise. Other lines, such as the member list read and the online line, which no person waits for, wait for the connection.
_Avoid_: Outbox (that finishes the actions of an event), buffer

**Lost message**:
A Discord message that the send queue gave up on, so it did not reach the game. It gets the error mark, one log line, and one count in a metric, each with the same reason: a repeat, a second refusal for speed, another refusal, no answer, too old, a lost connection, or a stop. A message in parts is lost once. A message that a mute or a ban of its author keeps out never enters the send queue, so it gets only the error mark. A message whose last line is already on its way at a stop does not count as lost, because nobody knows whether it arrived.
_Avoid_: Dropped message

**Outbox**:
The last part of the core that the actions of an event pass before they leave it. It takes out what Discord would refuse, holds back a role job while the role sync queue is full, keeps the held posts, gives each alert and audit entry its channel, and answers a press that no feature answered.
_Avoid_: Send queue (that holds the messages that go into the game), post queue (that is outside the core)

**Held post**:
A post or DM that the core keeps back because its card waits for the upload of a player's first head emoji or for the UUID of its player, or because an earlier post to the same channel or DM waits. The answer to the UUID lookup gives the card its head and, for a player who joined the guild, the line about the invite. A held post goes out when its card has what it waits for or cannot get it, after 5 seconds, or at once on a stop. The posts to one channel or DM keep their order. An answer to an interaction and an edit are never held. In the code, the `HeldPosts` keep them, and a `HeadWait` says what a card waits for.
_Avoid_: Queued post (that is in the post queue), pending post

**Echo**:
A line in guild chat or officer chat that the bridge account wrote itself, as Hypixel shows it back.
_Avoid_: Loopback, mirror line

**Rejection**:
A reply from Hypixel that it did not deliver a message or carry out a guild command from the bridge account. For example, the message repeats the last message, or the player outranks the bridge account.
_Avoid_: Error, bounce

**Boundary**:
The place where an answer of Hypixel starts or ends, which Hypixel shows with a dashed divider line. Where game text comes in, the bridge turns each divider into a boundary, which is not text, and drops each empty line, so no other part of the bridge reads dashes or empty lines. A divider with a title, such as "Guild: Message Of The Day", keeps its title. A divider that Hypixel glues to the end of a line is a boundary after that line. Dashes at the end of a player's chat message are the player's text. In the code, `Boundary` holds it.
_Avoid_: Frame line, separator

**Game line**:
A line that the bridge account sends into the game, such as `/gc hello` or `/g kick`, at most 255 bytes long. Free text that someone writes for it, such as a message or a kick's reason, passes the filtered words first. In the code, it is a `GameLine`.
_Avoid_: Command (that a member runs), in-game command

**Guild command in flight**:
A guild command that the bridge account sent, such as a kick or `/g online`, while the bridge waits for Hypixel's answer. Hypixel answers in order, so a line goes to the first command in flight that takes it. A guild read takes a framed answer. Every other one takes one reply, which also takes its usual way, as the other lines do. The runner keeps its game line, and its kind knows how it reads the reply, the guild permission that a refusal shows the bridge account's rank lacks, and what its outcome feeds, such as an officer's reply, an audit entry, the purge, an offer, the MOTD save, or a boop. The outcome comes once: answered, failed, refused for a permission, or no answer after 10 seconds. A refusal for speed sends the game line again once, also when it comes after the next line went out, and it never fails that next line. A refusal that comes more than 3 seconds after the command went out, when a later line went out since, belongs to that later line. A second refusal fails the command at once in plain words, also a read that takes no refusal, such as `/g online`. In the code, such a kind is a `GuildCommand`, and the `Runner` keeps all the commands in flight. A kind that a command's guild entry describes is an entry command.
_Avoid_: Waiter, pending command

**Entry command**:
A guild command in flight for a command whose definition has a guild entry, such as a kick by an officer action, the rank of an invite once the player joined, or a command that the bridge runs on its own and only audits. The guild entry gives its kind, how it reads Hypixel's one reply, and the guild permission that its game line needs, so an entry command only names the player and says what its outcome feeds, such as the officer's answer or an audit entry. In the code, it is an `EntryCommand`, which every such command implements, and which makes it a `GuildCommand`.

**Guild read**:
A guild command in flight that only reads what Hypixel shows: `/g members`, `/g online`, `/g info`, `/g motd list`, `/g mypermissions`, or a member's query, such as /top. Each kind of read knows its game line, how Hypixel's answer to it ends, and what the answer feeds, such as the member list, the online list, or the overview. Hypixel frames the answer with boundaries, and its lines go nowhere else. A refusal outside a frame is the whole answer, except for `/g online`, whose refusal takes its usual way. The member list and the online list read Hypixel's list of members by rank in the same way. In the code, a guild read is a `GuildRead`.

**Filter**:
The list of filtered words that the game never sees.
_Avoid_: Blocklist, word list

**Filtered word**:
A word or phrase on the filter. The bridge censors it in Discord messages and names before they reach the game.
_Avoid_: Blocked word, bad word

**Notice**:
A post in a bridge channel about the bridge itself, such as that it is online, offline, or reconnecting. It is small text on a card without a color bar. The online notice starts with the online mark, the offline notice with the offline mark, and the reconnecting notice has no mark. The first online notice after an update ends with the new version: "Bridge is online. Updated to version 0.1.4". A new install, a downgrade, a restart with the same version, and a later reconnect show no version.
_Avoid_: Announcement, status message

**Card**:
A message of the bot in Discord's layout components: a box in a color, with sections, buttons, and at times a line under the buttons. A card that names a player shows the player's head emoji before the bold name, and a card about one player in depth, such as a lookup answer or a join request, shows the head large beside its first section instead, as does a post in the card chat look with the large head. A card names its player by UUID for the head, and a card whose player has no UUID goes without a head. Every post, answer, alert, and audit entry of the bridge is a card, such as the join request, the answer to a slash command, and the post about a player who joined the guild. A card holds at most 4,000 characters of text.
_Avoid_: Embed (only the embed chat look uses one), panel (the `/config` screen)

**Press**:
A member's use of a control on a message of the bot: a press of a button, a pick in a menu, or a sent form, on a card or on the `/config` panel. The bridge reads what a press means from the ID of its control, which the bridge wrote, and answers every press, also one whose control it no longer knows. `/config` itself is a slash command, not a press. In the code, a press is a `Press`.
_Avoid_: Click, panel input, button press (a press can be a menu pick or a form)

**Art**:
A short hash of the image of an emoji that the bridge uploads: the first 8 bytes of its SHA-256, in hex. The build takes the art of each mark, and the bridge takes the art of each face that it downloads. The bridge keeps the art of each mark and head emoji that it uploaded, by the emoji's ID, with the time of each head's last check, so it can tell new art from the art that the app has. In the code, the art of a head emoji or a mark is an `Art`. A `HeadArt` holds a head's art with its check time. `Mark::art` gives the built art of a mark as text, which the bridge compares with the text inside an `Art`.

**Head emoji**:
A player's head as an emoji of the bot's Discord application, named by the player's UUID without dashes, which any server can show. The bridge lists the emojis at the start and uploads a head the first time a card needs it. A card post to a channel, such as a chat line in the card look, a guild notification, or a login notice, goes out at once with the blank mark in the head's place, and the bridge edits the head into it when the upload answers. One edit fills each such post of the run. After a failed upload of a new head, the post keeps the blank mark. When only the upload of a new face for an existing head fails, the edit puts in the old head. Another card, or a card post while the app lacks the blank mark, waits a few hundred milliseconds for the upload, and goes without the head after 5 seconds or when the upload failed. The bridge does not try a failed upload again until the next start. Players change skins, and the heads may be cached for 4 hours, so the bridge downloads the face again the next time a card needs a head that it uploaded or checked more than 4 hours ago. The card shows the old head and does not wait for the check. When the face has the same art, the emoji stays for another 4 hours. Otherwise the new face goes up under the head's second name, which spells the UUID's digits 0 to f as the letters g to v, and the old emoji goes only after that upload. A failed check leaves the old head. The next new face takes the first name again. Near Discord's limit of 2000 emojis, the least recently used head makes room, but never a head whose new face is on the way. The heads come from nmsr.nickac.dev.
_Avoid_: Avatar, skin icon, face (the image that the emoji is made from)

**Face**:
The image of a player's head that the head service gives for the player's skin now, 128 pixels wide. The bridge downloads it to upload a head emoji and for each 4-hour check, and a card or a post as the player shows it by its link. A face is no emoji: the head emoji is the face as an emoji of the bot's application.
_Avoid_: Head image, skin

**Mark**:
An emoji of the bot's Discord application before a line, which says at a glance what the line is about: online, offline, disconnected, success, warning, banned, link, join request, SkyBlock level, joined, kicked, or left, and the three setup marks. The blank mark is fully transparent and holds the place of a head emoji that is still uploading. In a login group, it also stands for the head of a player whose UUID the bridge still looks up, or whom Mojang cannot name. It has no Unicode emoji: without it, a post outside a login group waits for the head. In the code, the posts that show the blank mark until their edit are the `BlankMarks`, each a `BlankMarkPost`. Each page of the `/config` panel also has a page mark, in the color of its topic: blurple for Members, sky blue for Chat, light red for Staff, and slate for Bridge. A rejected Discord message gets the error mark as its reaction. Each mark is named after its image in `assets/emojis`, such as `online`, or `page_bans` for a page mark. The bridge uploads each mark that the list of emojis at the start lacks. A listed mark whose art differs from the art in this version, or whose art the bridge does not know, is deleted and uploaded again under its name. Until a mark exists, or when the list or the upload failed, the bridge shows the Unicode emoji that the mark replaced, such as 🟢 for online and 🔴 for disconnected. A mark counts against Discord's limit of 2000 emojis, but no head emoji takes its place, and when the app is full, the least recently used head makes room for a mark. In the code, a mark is a `Mark`.
_Avoid_: Icon, icon set, status emoji

**Chat look**:
How the bridge shows lines from the game in a bridge channel, one post for each line as soon as it comes: a card, an embed, or a post as the player. The Embed choice is the embed look. A card puts the name in bold over the line, with the author's head emoji before the name, the head large beside it, or no head. An embed puts the name, with or without the head, over the line as its author. A post as the player goes through a webhook of the bot with the player's name and head, as plain text or as a card. Where Discord refuses the webhook, the lines go as embeds. Where the bot lacks Embed Links, an embed goes as a card with the small head instead, because Discord refuses the embed but not the card. The settings of the look add the Hypixel rank before the name, as "[MVP+] Steve", and the guild rank's tag, which guild chat shows after the name. A card shows the tag in small text under the line, an embed in its footer, and a post as the player in its name, as "Steve [SWEAT]". A card and an embed can also show the time, and take their side color from the Hypixel rank, the + of MVP+ and MVP++, the tag, or no color. Every look keeps the bold, italics, underline, strikethrough, and spoilers that players type, and shows headings, subtext, block quotes, masked links, and mentions as typed. A reply to a post in any look names its player in the game: a card and an embed name the player in the post, and a post as the player is found by its message ID, or by its name after a restart. In the code, the look of a post is a `Look`.
_Avoid_: Chat style, chat format, message style, option

**Author**:
The player who wrote a line in guild chat or officer chat. The player directory looks up the author's UUID once for each line. The relay posts the line at once, and the author's online status, the head of a card in the chat look, the player of a reply to a post as the player, and a command on the line all take that one answer. A command waits for the answer, keeps its cooldown by the UUID, and answers with the directory's text when Mojang cannot name the author. In the code, the author of relayed lines is a `LineAuthor`: the name, the Hypixel rank, and the guild rank's tag as the game shows them, their colors, and how far the lookup has come.
_Avoid_: Sender, speaker

**Post tag**:
A number that the bridge gives a post whose message ID it needs later, such as a join request, an approval request, the sign-up message, or the DM about an offer. Discord's answer carries the tag back, so the ID reaches the feature that made the post, even when one player has two join requests.
_Avoid_: Post ID, nonce

**Status card**:
The alert that the bridge posts in the log channel when an admin sets it, and again when the bot can view and post in it after it could not: the overview's status lines for the connection to Hypixel and the relay, and any current problem.
_Avoid_: Status message, welcome card

**Alert**:
A message in the log channel that tells staff about the state of the bridge, such as a connect, a kick, or a login prompt.
_Avoid_: Log message, guild notification

**Unhandled line**:
A chat line from the game that the bridge does not understand and that no waiting guild command takes, such as a lobby line or a message that Hypixel changed. A packet of boundaries only does not count, and neither do the MOTD that Hypixel shows the bridge account when it logs in and the Watchdog broadcast that Hypixel sends to every player. The bridge logs each one once a day with the number of times it came, so operators can send them in as feedback. It keeps at most 1,000 lines, and forgets the oldest first.
_Avoid_: Unknown message, unparsed line

**Trace note**:
What the bridge notes about one event for the event's trace, beside the event's actions: the kind of the line from the game that the event handled, such as `guild_chat`, the kind of the line that it sent to the game, such as `/g kick`, which earlier event queued that line, and the sends of the guild commands in flight that ended in the event. The bridge names the kind of a sent line where it queues the line, from the command or the relay, and never reads it back from the line's text. A trace note holds fixed names and the times of events, never a line's text or a name, and it changes nothing that members see. In the code, a trace note is a `TraceNote`, which `Core::handle_traced` gives back beside the actions.
_Avoid_: Trace action, span action

## Commands

**Command**:
An action that a member invokes by name, either in guild chat or in the Discord server, with the same meaning on both sides. In the game, it is also called a chat command.
_Avoid_: Bot command

**Command answer**:
What a command shows whoever ran it, in two forms with the same facts: one line in the game, and a card on Discord. A player in guild chat or officer chat gets the line in that chat, and the bridge channel shows it as the game does. While the switch for commands in the game is off, that player gets no answer, and only a link code still works. A member with the prefix in a bridge channel gets the line in the paired chat. A slash command gets the card, and from a bridge channel the paired chat gets the line too. A list that the game never gets, such as the /online list, reaches a player in the game as a card in the guild channel, and a member with the prefix as a reply to the message. A button that does what a command does, such as Unlink under the link hint, gets the card as a slash command does. A private answer shows the card only to the member, and puts no line in the paired chat. In the code, the `Requester` sends a `CommandAnswer`.
_Avoid_: Command result

**Alias**:
A short name of a command that works with the prefix, in the game and in a bridge channel, such as `!slayers` for `!slayer`. A slash command has only its name. Help shows the aliases next to each command, and no alias equals another command's name or alias.
_Avoid_: Shortcut, nickname

**Moderation command**:
A command that staff run on Discord. The bridge account then carries out a guild action, such as a mute, kick, invite, or leaving the guild. A mute or a kick is also called a punishment.
_Avoid_: Staff command

**Admin command**:
A command that only admins can run, such as /reconnect, /logout, /join, and /leave. /join and /leave are also moderation commands. A command permission can give /forcelink to a role.
_Avoid_: Operator command

**Suggestion**:
A guild member's name that Discord offers under a player option of a slash command while the member types, such as in /kick or /ban. The names come from the in-game member list, which also holds the offline members. Before the first full member list after a start, they come from the last seen times that the bridge keeps. The option still takes any name.
_Avoid_: Completion, hint

**Audit entry**:
A record in Discord of one moderation command: who ran it, what it did, and how Hypixel replied. It has a title, such as "Member kicked", labeled facts, such as the player, who ran it, and the reason, and a footer with the player's UUID and the time, beside the player's head. A setting change on the panel has an audit entry too, beside the avatar of the admin who changed it. An audit entry has no buttons.
_Avoid_: Mod log, action log

**Audit log reason**:
The short plain text that Discord's own audit log shows beside a change that the bot made on the Discord server, such as a synced role or nickname, or a new webhook. The core picks the reason of each role sync, such as "Steve is Officer in the guild" or "Unlinked from Steve". A sync that joins a waiting sync of the same member adds its reason after the earlier ones, and the earliest give way to stay within the 512 characters that Discord takes. It is not an audit entry, which the bridge posts itself.
_Avoid_: Audit entry, for this text

**Join request**:
A player's request to join the guild, which an officer accepts in the game or on Discord.
_Avoid_: Application, guild application

**Ban**:
The bridge's record that keeps a player out of the guild, with a reason, the officer who set it, and an optional end. It follows the player's UUID, so a new name does not escape it. Officers set and lift bans with /ban and /unban, or on the Bans page. Hypixel does not know about bans, so a banned player can join through an officer's invite in the game. The bridge kicks a banned player who joins, with an alert, and so it does with a banned player whom a member list shows and the last list did not, such as one who joined while the bridge was offline. Its alert then says that the player is in the guild, not that they joined. A ban that found the player in the guild asks the officer whether to kick them, and the bridge keeps that the kick is left to the officer, also across a restart, until it sees the player outside the guild. While a ban stands, the bridge keeps the messages of the player's linked Discord account out of the game and runs none of its commands with the prefix in the bridge channels.
_Avoid_: Blacklist, blocklist, using "ban" for a ban from the Discord server

**Daily limit**:
The most kicks, mutes, or bans that one officer can run through the bridge in the last 24 hours, each with its own limit. An action counts when it runs, and it stops counting 24 hours later. Admins have no limit.
_Avoid_: Quota, rate limit, cooldown

**Approval request**:
An officer's kick, ban, or demotion, with /demote or with /setrank to a lower rank, that waits in the officer channel until another officer or an admin approves or denies it. The officer who asked cannot answer it, and neither can an officer whose roles have that command turned off, and it ends unanswered after 24 hours or when the bridge restarts. Admins choose on the Limits page which actions need approval. An admin's action needs none.
_Avoid_: Vote, sign-off, second approval

**Command permission**:
An admin's choice on the Permissions page that turns one command on or off for a Discord role. An officer role starts with every moderation command, and any other role with none. A member whose role has a moderation command turned on runs it as an officer does, with the slash command or the prefix, and with the same daily limit and approval request. /forcelink is the one admin command that an admin can turn on for a role, in a section of its own, and it is off for every role until then. A role with /forcelink also opens the Link members page. Its `Definition` marks it as `grantable`. A member can use each command that any of their roles allows, and admins can use every command. Permissions go to roles only, never to single members: a role with one member covers one member.
_Avoid_: Grant, override, whitelist

**Guild rank**:
A rank in the guild, such as Member or Officer. Hypixel takes a rank's name in any case, so the bridge matches a rank in any case everywhere: in settings, rank rules, rank ceilings, invites, and the /online filter. It shows the guild's spelling where it knows it. The member list names only the ranks that members hold, and the guild data names every rank but the Guild Master, which is the top rank. The bridge joins the two into the guild's ranks in order, highest first, and keeps a rank that only the member list names. A rank's place in that order says which of two ranks is higher. In the code, a guild rank is a `Rank` and its place is a `Place`.
_Avoid_: Guild role

**Rank limit**:
The highest guild rank that an officer may give with /invite, /setrank, /promote, or /demote. For /setrank, /promote, and /demote, the member's current rank must be within it too, and so must the rank of a member whom an officer kicks, mutes, or bans. An officer without a rank limit kicks, mutes, and bans no member, but bans a player outside the guild. An officer's rank limit is the rank below their own guild rank, which the bridge reads through their link and the member list, or the highest rank ceiling of their roles, whichever is higher. Admins have no rank limit, and every rank that the bridge gives is in the rank reach. A command that gives a rank, or a kick, a mute, or a ban by an officer, waits for the member list before the bridge has it. Automatic ranks keep to the rank rules instead.
_Avoid_: Rank cap, max rank

**Rank reach**:
The ranks that the bridge account can give, and the members that it can kick or move: those below its own rank, because Hypixel holds it to them. Until the member list names the bridge account's rank, the rank reach holds nobody, so the pickers of a rank ceiling and the rank rules and the rank suggestions offer no rank, and the purge and a rank change answer "The bridge account's guild rank is not known yet."
_Avoid_: Account rank, kickable ranks

**Rank ceiling**:
The highest guild rank that the members of a Discord role may give, which admins set on the Permissions page. It covers officers who have no guild rank in this guild, such as officers of a sister guild. A member with several roles has the highest of their roles' rank ceilings.
_Avoid_: Max rank, rank cap

**Officer action**:
One run of a moderation command or a ban, from a slash command, a command with the prefix in a bridge channel, the member card, the Bans page, or the purge. It passes its gates in a fixed order: the officer's level, the daily limit, the player's UUID for an invite, a ban, a rank change, or an officer's kick or mute, the rank limit, the name check, the approval request, the count against the daily limit, and the run. An entry that shows a form first, such as a button of the member card, checks the level with the same rule before the form. The first gate then works out the action's level once, and the action keeps it across every wait. After each wait, the action goes on at the next gate, and it checks the daily limit again. In the code, it is an `OfficerAction`.
_Avoid_: Moderation request, ban request

**Invite**:
A guild invite that an officer sends with /invite, or with `!invite` in a bridge channel. The bridge first finds the player's UUID, and it sends no invite to a guild member or a banned player. It keeps each invite that Hypixel took by the UUID for as long as Hypixel's invite lasts: 5 minutes, or 24 hours for an offline player, whose 5 minutes start when they come online. A player who joins in that time gets a join notice that names the officer. An invite can give a rank within the rank limit, which the bridge gives the player with `/g setrank` once they join. The bridge keeps its invites, with the officer and the rank, across a restart. An invite that an officer sends in the game is not the bridge's.
_Avoid_: Invitation (Hypixel's invitation of the bridge account to a guild), offer (a waitlist offer holds a slot and includes an invite)

**Invitation**:
Hypixel's invitation of the bridge account to a guild, which any player can send. Until the bridge account has been in a guild once, the bridge accepts the first invitation by itself, for the setup. While that join is in progress, and after it, it posts each invitation in the log channel with an Accept button, which only admins can press. Hypixel's "/guild accept" hint can name another player than the inviter, such as the guild's Guild Master, and Hypixel refuses the inviter's name then, so the bridge accepts with the name in the hint. The audit entry of an accepted invitation names the inviter and the guild, not the name in the hint. The button works only while the bridge account is outside a guild, because in a guild Hypixel reads the same command as accepting a join request. The bridge handles each invitation in Hypixel's list at login of those that came while the account was offline the same way. The bridge keeps whether the account was ever in a guild across a restart. When the account joins a guild, admins get an alert in the log channel instead of a join card in the guild channel. The bridge knows the account's own join from the guild's join line, or from the line that Hypixel shows only the account, which names the guild in its own colors, so a player's chat cannot fake it. When both lines come, the bridge handles the join once.
_Avoid_: Invite (an officer's invite of a player), auto-accept (of a join request)

**Purge**:
The kicks of all guild members who fail a stay condition. An admin starts it on the Purge page, which is under the Members topic, checks the list, and confirms. While the list shows, the page's Back button leads back to the Purge page. The kicks then run one at a time until the list ends or the admin presses Stop, and after the last one, the Back button leads back to the Purge page. Each kick has an audit entry, and no kick counts against a daily limit, because only admins purge. Only members in the rank reach are on the list. The list is view state of the panel that found it, and one purge runs at a time.
_Avoid_: Cleanup, mass kick, prune

**Stay condition**:
A rule that a guild member must meet to stay off the purge list: at most a number of days since last seen, or, with the Hypixel API key, at least an amount of guild experience in 7 days. With the key, a member who joined fewer days ago than the new member protection is never on the list.
_Avoid_: Requirement, activity check

**Protected rank**:
A guild rank whose members are never on the purge list. Admins pick the protected ranks on the Purge page from every guild rank. While the bridge account's rank reaches no rank, a note under the picker says that its rank can't kick anyone yet and that the protected ranks take effect once it has a higher rank.
_Avoid_: Exempt rank, immune rank

**Automatic ranks**:
The bridge's own promotions of guild members by the rank rules, once a day while an admin has turned them on. The day's run starts only once the member list shows that the bridge account is in a guild. The ranks of the rules form a ladder in the guild's order, and the lowest is the starting rank. A member moves only up the ladder, to the highest rank whose conditions they meet, one or more steps at once, so officers demote by hand. Members of a rank off the ladder are never touched. A promotion outside the rank reach is left out, and the page and the overview say that nobody can move up to that rank. Each promotion has an audit entry and counts against no daily limit. The run uses guild data that the bridge read in the last hour, or else reads the guild data and the member list. It waits for the UUID of each member of a chosen rank, and while a rank rule asks for a SkyBlock level, it refreshes the levels that are a day old. The bridge keeps each level with the time of Hypixel's answer, also across a restart, and forgets the level of a member who left the guild. A read from Hypixel for the run that fails with a server error, a timeout, or a connection error goes again up to 3 times, after 30 seconds, 2 minutes, and 5 minutes. If a UUID, a level, or the guild data is still missing, the run skips and comes again an hour later, with one alert until a run completes. That later run takes the last good read of the guild data while it is less than a day old, and reads only what it missed. If a rank above the starting rank has no condition, it skips the day with an alert.
_Avoid_: Auto-promote, rank sync

**Rank rule**:
A guild rank on the ladder of automatic ranks, with the conditions to reach it: at least an amount of guild experience in 7 days, a number of days in the guild, or a SkyBlock level. The starting rank, the lowest on the ladder, has no conditions, and every rank above it needs at least one, so Save and Confirm are refused until it has one. When Save makes a rank with conditions the start, it removes them, and the preview says so. A change to the rules counts only after the preview, which lists every member that the rules would promote with the current and new rank, and an admin's Confirm. Confirm works only once the preview knows the UUID of every member of a chosen rank and every level it needs. The preview also counts the members without a join date, whom a days rule cannot move. Each panel keeps its own preview, page, and draft of the rules, which starts from the rules in use at the panel's first change. When another panel confirms other rules after that, Confirm is refused, and the admin opens the page again.
_Avoid_: Rank requirement, promotion condition

**Auto-accept**:
The bridge accepts a join request without an officer. The player must not be banned and must have a link, and an admin can ask for a minimum SkyBlock level. Admins turn it on on the Joining page.
_Avoid_: Auto-join, auto-approve

**Welcome message**:
The line in guild chat that greets a player who joined the guild. Admins turn it on and write its template on the Joining page, with `{player}` for the player's name. A banned player gets none.
_Avoid_: Greeting, join message

**Waitlist**:
The queue of linked players who wait for a free slot in a full guild. Players join and leave it with the buttons of the sign-up message, which an admin posts on the Joining page. A banned player cannot join it, and a ban takes a waiting player off it.
_Avoid_: Queue list, application list

**Sign-up message**:
The card with the Join and Leave buttons of the waitlist, and a bar with the number of players who wait. The bridge keeps it up to date, and posts it again when someone deletes it.
_Avoid_: Waitlist panel, queue message

**Offer**:
A free slot that the waitlist holds for 24 hours for the first player in the queue. The player gets a guild invite and a DM. The offer ends when the player joins, presses Later or No thanks, or after 24 hours.
_Avoid_: Invite (the guild invite is only one part of an offer), reservation

**Link**:
The pairing of one Discord member with one Minecraft account, which the member proves in guild chat or through their Hypixel profile. An admin can also set one with /forcelink, and the bridge makes auto-links. The bridge keeps each link by the player's UUID and shows the name from the player directory.
_Avoid_: Connection

**Auto-link**:
A link that the bridge makes without the member, because the player is in the guild and their Hypixel profile names the member's Discord username. It never replaces a link, and the member hears about it the next time they speak in a bridge channel. That notice is private: a DM, or when the DM does not go out, a short reply in the channel that pings the member, and whose Show button gives the notice to the member only. The reply goes when the member presses Show, after 5 minutes, or at a stop, after which the notice waits for the next message. The notice has two buttons: Keep link closes it, and Unlink removes the link.
_Avoid_: Auto-verify

**Link members**:
The page under Members where admins, and roles with /forcelink, link unlinked guild members to their Discord accounts, such as in a new guild, so the members don't each run /link. Admins open it, and so does a role that has /forcelink on the Permissions page. It reads every member of the Discord server, which needs the Server Members intent, and the Discord name on each unlinked member's Hypixel profile, one profile at a time, and it says how far the reads got. It lists the unlinked members, 20 to a page, each with its suggestion. "Link N suggested" links, after a preview, only the members whose Hypixel profile names a server member's username with no conflict. The review shows one card for each unlinked member: Link links and moves on, Skip moves on, and a pick in the member menu links that member and moves on. A link made here never replaces a link, never links a bot, skips a player who left the guild, waits while the member list can't tell that the player is still in it, writes an audit entry that names the member who pressed, runs the role sync at once, and sends the member nothing. In the code, the page's suggestions are `link_suggestions`.
_Avoid_: Bulk link, mass link

**Link suggestion**:
A server member whom Link members offers for an unlinked guild member, from three sources, strongest first: the player's Hypixel profile names the member's username, ignoring case and an old #1234 tag, which is the only proof; the profile names the member's display name or nickname instead; or a name of the member equals the Minecraft name, ignoring case and `_`, `.`, `-`, and spaces. When none of these finds a server member, a nickname that holds the Minecraft name as a whole word, such as "Sir Mossy (EU)", counts as a name match, but only when exactly one server member without a link has such a nickname. A server member with a link is never suggested. A player with more than one candidate, or a member who is the candidate of more than one player, is a conflict, and the member who reviews picks.
_Avoid_: Match, guess

**Name change**:
A new Minecraft name of a guild member, which the bridge notices by UUID when Mojang gives the player directory a new name, such as after the member list or a chat line shows a name that the directory does not know. A linked member keeps the link, because it follows the UUID, and the officer channel gets a post such as "Steve is now Alex".
_Avoid_: Rename, name update

**Verification**:
The Discord roles and nickname that follow a link: the verified role for every linked member, the guild member roles while the player is in the guild, the join roles, and the rank roles. A role at or above the bot's highest role is neither given nor taken, because Discord refuses it, and once the bot's role moves above it, a sync run gives or takes it. Nickname sync skips a member with an exempt role, which is a role from the nickname exempt roles, and a member whom Discord refuses to rename, such as the server owner or a member above the bot. Each rename comes with the roles at or above the bot's highest role and the exempt roles, and the Discord adapter skips the rename of a member who has one of them after the sync, in the read of the member that each sync does anyway. The renames of a nickname preview come without the exempt roles, because the preview left those members out. A member who loses their exempt role gets the Minecraft name again at the next sync.
_Avoid_: Verify, for the link itself

**Sync run**:
The role sync or nickname sync of many linked members at once, one member at a time: after a change of a role sync setting or a permission that it needs, which syncs every link, and after nickname sync turns on, which renames the members that its preview listed. The Role sync, Rank roles, and Nicknames pages show its progress with a Stop button, and its summary after the last member, with each member that failed and why, except a member whom Discord refused to rename, whom the Nicknames page lists, until one of those pages opens again. The log channel gets one entry for the whole run. Stop ends the run after the member in flight, and the members that it did not reach keep their old roles and nickname until the next sync. A new change during a run starts it over with every member. A sync of one member, such as after a new link, is no run. Without Manage Roles, a change of a role sync setting starts no run, because it could change no roles, and only the nicknames sync. The roles that would leave then wait in the kept state, so they also wait across a restart: a role that the bridge no longer manages, which leaves the linked members only, the roles of a member who unlinks, and the join roles of a linked member who left the guild while their role sync waited for room in the role sync queue. Once Discord shows that the bot has Manage Roles, they leave, and a role that the bridge no longer manages leaves with a run. In the code, it is a `SyncRun`, and the roles that wait are `WaitingRemovals`.
_Avoid_: Bulk sync, batch

**Nickname preview**:
What the Nicknames page shows when an admin turns nickname sync on, before the setting changes: the bridge reads each linked member's name and roles on the Discord server, then lists each member that it would rename with the name today and the Minecraft name, 20 to a page, and counts those that it leaves out: already named right, with an exempt role, refused by Discord, or not on the server. Rename saves the setting and starts a sync run over the listed members, and waits while another sync run is going. Back leaves nickname sync off. Each panel keeps its own preview and page. A variable that sets nickname sync skips the preview.
_Avoid_: Rename preview

**Join role**:
A Discord role that the bridge gives a linked member once: when the member joins the guild, or links while in the guild. A member who removes a join role, or whose join role an admin removes, does not get it back. The bridge keeps the join roles that it gave by the player's UUID. When that member leaves the guild or unlinks, the bridge removes all join roles and forgets them, so a return gives them again. A join role that an admin adds goes at once to every linked member in the guild who has not had it. A guild member role, by contrast, is given back when removed.
_Avoid_: Welcome role, starter role, one-time role

**Boop**:
Hypixel's `/boop <player>`, which sends the player a private "Boop!". The boop command makes the bridge account send one for a member.
_Avoid_: Poke, ping

**Lookup**:
A command that answers with data from the Hypixel API, such as a player's SkyBlock profile.
_Avoid_: Stats command, API command

**Profile**:
One SkyBlock save of a player. A player can have several profiles, and a co-op profile has several members. The selected profile is the one that the player plays now.
_Avoid_: Save, island

**SkyBlock level**:
A player's level on one profile. Each level takes 100 SkyBlock experience.
_Avoid_: SB level, Skyblock XP

**Member profile**:
A player's own part of one profile, such as their skills, Catacombs, and slayers. A co-op profile has one member profile for each member.
_Avoid_: Player profile, stats

**Skill average**:
The mean level of the ten skills that SkyBlock counts: Farming, Mining, Combat, Foraging, Fishing, Enchanting, Alchemy, Carpentry, Taming, and Hunting. Runecrafting and Social do not count.
_Avoid_: SA, average skill level
