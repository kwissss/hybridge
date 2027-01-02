# Configuration

Hybridge needs only `HYBRIDGE__DISCORD__TOKEN` to start. Admins, and members with Manage Server, set most other settings with `/config` on Discord. The table marks the ones that only a variable sets.

An environment variable can set each setting too. It then locks that setting in `/config`. To read a value from a file, add `_FILE` to the name of the variable, for example `HYBRIDGE__DISCORD__TOKEN_FILE`. If a variable is wrong, Hybridge logs all the errors and does not start.

## Settings

Where a row lists several values, the first one is the default.

| Setting                         | Variable                                   | Default                                                                                  |
| ------------------------------- | ------------------------------------------ | ---------------------------------------------------------------------------------------- |
| `discord.token`                 | `HYBRIDGE__DISCORD__TOKEN`                 | required, only with the variable                                                         |
| `discord.server`                | `HYBRIDGE__DISCORD__SERVER`                | none, the server where `/config` first opens                                             |
| `discord.guild_channel`         | `HYBRIDGE__DISCORD__GUILD_CHANNEL`         | none                                                                                     |
| `discord.officer_channel`       | `HYBRIDGE__DISCORD__OFFICER_CHANNEL`       | none                                                                                     |
| `discord.log_channel`           | `HYBRIDGE__DISCORD__LOG_CHANNEL`           | none                                                                                     |
| `discord.alert_role`            | `HYBRIDGE__DISCORD__ALERT_ROLE`            | none                                                                                     |
| `discord.officer_roles`         | `HYBRIDGE__DISCORD__OFFICER_ROLES`         | none                                                                                     |
| `discord.admin_roles`           | `HYBRIDGE__DISCORD__ADMIN_ROLES`           | none                                                                                     |
| `discord.admin_users`           | `HYBRIDGE__DISCORD__ADMIN_USERS`           | none, as `123,456` with Discord user IDs, only with the variable                         |
| `discord.verified_role`         | `HYBRIDGE__DISCORD__VERIFIED_ROLE`         | none                                                                                     |
| `discord.link_channel`          | `HYBRIDGE__DISCORD__LINK_CHANNEL`          | none                                                                                     |
| `discord.guild_member_roles`    | `HYBRIDGE__DISCORD__GUILD_MEMBER_ROLES`    | none, as `123,456`                                                                       |
| `discord.join_roles`            | `HYBRIDGE__DISCORD__JOIN_ROLES`            | none, as `123,456`                                                                       |
| `discord.rank_roles`            | `HYBRIDGE__DISCORD__RANK_ROLES`            | none, as `Officer=123,Member=456`                                                        |
| `discord.sync_nicknames`        | `HYBRIDGE__DISCORD__SYNC_NICKNAMES`        | `false`                                                                                  |
| `discord.nickname_exempt_roles` | `HYBRIDGE__DISCORD__NICKNAME_EXEMPT_ROLES` | none, as `123,456`                                                                       |
| `discord.auto_link`             | `HYBRIDGE__DISCORD__AUTO_LINK`             | `false`                                                                                  |
| `relay.chat_look`               | `HYBRIDGE__RELAY__CHAT_LOOK`               | `card` or `player`                                                                       |
| `relay.card_head`               | `HYBRIDGE__RELAY__CARD_HEAD`               | `small`, `large`, or `off`                                                               |
| `relay.player_post`             | `HYBRIDGE__RELAY__PLAYER_POST`             | `text` or `card`                                                                         |
| `relay.chat_time`               | `HYBRIDGE__RELAY__CHAT_TIME`               | `false`                                                                                  |
| `relay.hypixel_rank`            | `HYBRIDGE__RELAY__HYPIXEL_RANK`            | `false`                                                                                  |
| `relay.guild_rank`              | `HYBRIDGE__RELAY__GUILD_RANK`              | `true`                                                                                   |
| `relay.chat_color`              | `HYBRIDGE__RELAY__CHAT_COLOR`              | `rank`, `plus`, `guild_rank`, or `none`                                                  |
| `relay.link_encoder`            | `HYBRIDGE__RELAY__LINK_ENCODER`            | `pridge` or `none`                                                                       |
| `relay.reactions`               | `HYBRIDGE__RELAY__REACTIONS`               | `true`                                                                                   |
| `relay.minecraft_names`         | `HYBRIDGE__RELAY__MINECRAFT_NAMES`         | `false`                                                                                  |
| `relay.only_linked`             | `HYBRIDGE__RELAY__ONLY_LINKED`             | `false`                                                                                  |
| `relay.filtered_words`          | `HYBRIDGE__RELAY__FILTERED_WORDS`          | none, as `word,two words`                                                                |
| `guild_notifications.logins`    | `HYBRIDGE__GUILD_NOTIFICATIONS__LOGINS`    | `grouped`, `on`, or `off`                                                                |
| `joining.auto_accept`           | `HYBRIDGE__JOINING__AUTO_ACCEPT`           | `false`                                                                                  |
| `joining.min_level`             | `HYBRIDGE__JOINING__MIN_LEVEL`             | `0`                                                                                      |
| `joining.max_coleweight_place`  | `HYBRIDGE__JOINING__MAX_COLEWEIGHT_PLACE`  | `off`, or the lowest Coleweight place that may join, such as `17000`                     |
| `joining.waitlist_channel`      | `HYBRIDGE__JOINING__WAITLIST_CHANNEL`      | none                                                                                     |
| `inactivity.max_duration`       | `HYBRIDGE__INACTIVITY__MAX_DURATION`       | `30d`, as `2 weeks` or `14d`                                                             |
| `joining.welcome`               | `HYBRIDGE__JOINING__WELCOME`               | `false`                                                                                  |
| `joining.welcome_template`      | `HYBRIDGE__JOINING__WELCOME_TEMPLATE`      | `Welcome to the guild, {player}!`                                                        |
| `limits.kicks`                  | `HYBRIDGE__LIMITS__KICKS`                  | `10` a day, or `off`                                                                     |
| `limits.mutes`                  | `HYBRIDGE__LIMITS__MUTES`                  | `20` a day, or `off`                                                                     |
| `limits.bans`                   | `HYBRIDGE__LIMITS__BANS`                   | `5` a day, or `off`                                                                      |
| `approval.kick`                 | `HYBRIDGE__APPROVAL__KICK`                 | `false`                                                                                  |
| `approval.ban`                  | `HYBRIDGE__APPROVAL__BAN`                  | `false`                                                                                  |
| `approval.demote`               | `HYBRIDGE__APPROVAL__DEMOTE`               | `false`                                                                                  |
| `purge.last_seen_days`          | `HYBRIDGE__PURGE__LAST_SEEN_DAYS`          | `off`, or a number of days                                                               |
| `purge.min_experience`          | `HYBRIDGE__PURGE__MIN_EXPERIENCE`          | `off`, or a number                                                                       |
| `purge.new_member_days`         | `HYBRIDGE__PURGE__NEW_MEMBER_DAYS`         | `off`, or a number of days                                                               |
| `purge.protected_ranks`         | `HYBRIDGE__PURGE__PROTECTED_RANKS`         | none, as `Guild Master,Officer`                                                          |
| `auto_ranks.enabled`            | `HYBRIDGE__AUTO_RANKS__ENABLED`            | `false`                                                                                  |
| `auto_ranks.demote_lost_place`  | `HYBRIDGE__AUTO_RANKS__DEMOTE_LOST_PLACE`  | `false`                                                                                  |
| `hypixel_news.status`           | `HYBRIDGE__HYPIXEL_NEWS__STATUS`           | `true`                                                                                   |
| `hypixel_news.skyblock_updates` | `HYBRIDGE__HYPIXEL_NEWS__SKYBLOCK_UPDATES` | `true`                                                                                   |
| `hypixel_news.patch_notes`      | `HYBRIDGE__HYPIXEL_NEWS__PATCH_NOTES`      | `true`                                                                                   |
| `hypixel_news.new_mayor`        | `HYBRIDGE__HYPIXEL_NEWS__NEW_MAYOR`        | `false`                                                                                  |
| `hypixel_news.election_opens`   | `HYBRIDGE__HYPIXEL_NEWS__ELECTION_OPENS`   | `false`                                                                                  |
| `hypixel_news.fishing_festival` | `HYBRIDGE__HYPIXEL_NEWS__FISHING_FESTIVAL` | `false`                                                                                  |
| `hypixel_news.spooky_festival`  | `HYBRIDGE__HYPIXEL_NEWS__SPOOKY_FESTIVAL`  | `false`                                                                                  |
| `hypixel_news.season_of_jerry`  | `HYBRIDGE__HYPIXEL_NEWS__SEASON_OF_JERRY`  | `false`                                                                                  |
| `hypixel.api_key`               | `HYBRIDGE__HYPIXEL__API_KEY`               | none, only with the variable                                                             |
| `hypixel.guild_key`             | `HYBRIDGE__HYPIXEL__GUILD_KEY`             | none, only with the variable                                                             |
| `commands.prefix`               | `HYBRIDGE__COMMANDS__PREFIX`               | `!`, one of `! ? . - + $ % & = * _ ~ >`                                                  |
| `commands.in_game`              | `HYBRIDGE__COMMANDS__IN_GAME`              | `true`                                                                                   |
| `commands.fun`                  | `HYBRIDGE__COMMANDS__FUN`                  | `true`                                                                                   |
| `commands.8ball_answers`        | `HYBRIDGE__COMMANDS__8BALL_ANSWERS`        | none, as `not today\|ask Bob, he knows`                                                  |
| `commands.auction_prices`       | `HYBRIDGE__COMMANDS__AUCTION_PRICES`       | `true`                                                                                   |
| `commands.networth`             | `HYBRIDGE__COMMANDS__NETWORTH`             | `true`                                                                                   |
| `coleweight.enabled`            | `HYBRIDGE__COLEWEIGHT__ENABLED`            | `true`                                                                                   |
| `coleweight.leaderboards`       | `HYBRIDGE__COLEWEIGHT__LEADERBOARDS`       | `false`                                                                                  |
| `chips.enabled`                 | `HYBRIDGE__CHIPS__ENABLED`                 | `false`                                                                                  |
| `chips.per_hour`                | `HYBRIDGE__CHIPS__PER_HOUR`                | `100`, or `off`                                                                          |
| `chips.daily`                   | `HYBRIDGE__CHIPS__DAILY`                   | `250`, or `off`                                                                          |
| `lowest_bins.url`               | `HYBRIDGE__LOWEST_BINS__URL`               | `https://lb.tricked.dev/lowestbins?type=auction&price=available`, only with the variable |
| `metrics.enabled`               | `HYBRIDGE__METRICS__ENABLED`               | `true`, only with the variable                                                           |
| `metrics.port`                  | `HYBRIDGE__METRICS__PORT`                  | `9090`, only with the variable                                                           |
| `backups.keep`                  | `HYBRIDGE__BACKUPS__KEEP`                  | `7` daily backups, or `0` for none, only with the variable                               |
| `player_history.keep`           | `HYBRIDGE__PLAYER_HISTORY__KEEP`           | `7d`, or a longer time such as `365d` or `forever`, only with the variable               |
| `updates.check`                 | `HYBRIDGE__UPDATES__CHECK`                 | `true`, only with the variable                                                           |
| `debug.raw_commands`            | `HYBRIDGE__DEBUG__RAW_COMMANDS`            | `false`, only with the variable                                                          |
| `debug.test_webhook`            | `HYBRIDGE__DEBUG__TEST_WEBHOOK`            | none, only with the variable                                                             |

With `updates.check`, Hybridge looks for a new version on GitHub once a day and [posts it in the log channel](operations.md#upgrades).

The setting `debug.raw_commands` is for test installs. While it is `true`, admins have [`/raw`](commands.md#raw-commands), which gives them full control of the bridge account.

The setting `debug.test_webhook` is for test installs too. It takes the ID of one Discord webhook. Hybridge then treats the messages of that webhook in the bridge channels as those of a member without roles, so a script can test the chat and the commands with the prefix. While `debug.raw_commands` is `true` too, a message of the webhook that starts with `/raw ` goes into the game as `/raw` does, so anyone who has the webhook's URL has full control of the bridge account.

With `discord.alert_role`, an alert in the log channel pings that role when somebody must act, for example when the bridge account needs a new login. [Alerts](operations.md#alerts) lists them all. In the role's settings on Discord, turn on "Allow anyone to @mention this role", or give the bot the Mention Everyone permission. Without one of them, Discord shows the mention and pings nobody.

The setting `guild_notifications.logins` decides how Discord shows logins and logouts:

- `grouped` gathers them in one post.
- `on` posts each one and keeps them all.
- `off` posts none.

Each year, on the date when a member joined the guild, Hybridge posts the anniversary in the guild channel and in guild chat, and no setting turns this off. Without a [Hypixel key](setup.md#hypixel-keys), it knows only the dates of members who joined while it ran.

With `discord.auto_link`, Hybridge links a player who joins the guild and whose Hypixel profile names their Discord account. It needs a [Hypixel key](setup.md#hypixel-keys), and it reads the profile once, when the player joins. An old name with a tag, such as `name#1234`, links nobody. After their next message in a bridge channel, the linked member gets a note with the buttons Keep link and Unlink.

Hybridge stores the player's UUID and the Discord username from the profile for 7 days. It searches the Discord server for that username once an hour, and after each start or lost connection to Hypixel as soon as it has read the member list, so a player who joins the server later is linked too. While the bridge account is outside a guild, Hybridge searches for nobody and links nobody this way. The searches go on once the account is in a guild again and the member list is read.

The name goes sooner when the player gets a link or leaves the guild, when the account already has a link, or when you turn the setting off. If two stored players name the same account, Hybridge links neither.

Auto-link also helps a guild member without a link who presses Join on a [competition](commands.md#competitions). If a stored name is their Discord username, Hybridge links that player at once. Otherwise it reads the profile of the one guild member who has the same name as their Discord username or their name on the server, and links them only when that profile names their username. It reads nobody else who is already in the guild.

The answer to the press names the player and has the button Unlink, which also takes the sign-up back while sign-ups are open. After Unlink, a press does not link that member again until the next restart. When Hybridge links nobody, the answer has the button Link my account.

With `discord.link_channel`, Hybridge posts the link message in that channel. It has two buttons, and only the member who presses one sees the answer:

- Link my account asks for the Minecraft name and links as [`/link <player>`](commands.md#commands) does. If the Hypixel profile can't link the member, the answer has a code for guild chat. There is no code when the profile names the member, but the player is outside the guild and linked to another member: an admin has to change that link. Without a Hypixel key, the press gives a code at once.
- Check my progress does the same as [`nextrank`](commands.md#commands) for a guild member, which also promotes them, and the same as [`requirements`](commands.md#commands) for a linked player outside the guild. While automatic ranks can't run, it shows everyone with a link the requirements. Without a link, the answer has the button Link my account, and says what the guild asks for if it has a minimum.

The button Check my progress is there while automatic ranks can run, or while the guild has a minimum SkyBlock level or a minimum Coleweight place. Hybridge updates the message when that changes.

If you clear the setting or pick another channel, Hybridge closes the old message. If someone deletes the message, Hybridge posts it again.

With `pridge` as the `relay.link_encoder`, the [Pridge](https://modrinth.com/mod/pridge) mod joins the parts of a long Discord message in the game again.

With `relay.reactions`, a member's reaction on Discord to a player's line shows in the same chat in the game.

With `relay.minecraft_names`, guild chat and officer chat show a [linked](commands.md#commands) member by their Minecraft name, also in a reply, a mention, and a reaction. A member without a link shows by their name on Discord, so they can still use the name of a player. To prevent that, turn on `relay.only_linked` too.

With `relay.only_linked`, only [linked](commands.md#commands) members can write in guild chat and officer chat, also when they are not in the guild. A message of anyone else stays on Discord, and the bot replies with how to link. Their commands still work, but the answers show only on Discord. Their reactions don't show in the game.

With `chips.enabled`, everyone who can use a bridge channel can get and bet [chips](commands.md#chips), which are play money. `chips.per_hour` is what an hour online pays a guild member, and `chips.daily` is what `daily` gives on the first day.

With `purge.last_seen_days`, the purge also lists members whom Hybridge has never seen in the game. For them, the days count from the first member list that has them. The review shows them as "not seen since" that day, also when they have enough guild experience. The days in which Hybridge couldn't see the guild don't count for anyone.

Until those days are over, the review only counts such a member, unless guild experience judges them. It also only counts a listed name whose player Hybridge can't find. The Show names button tells you who the counted members are.

With `auto_ranks.enabled`, Hybridge promotes the members by the rules on the Automatic ranks page. Automatic ranks need a [Hypixel key](setup.md#hypixel-keys). How a member gets a rank depends on its conditions:

- The daily run gives a rank that asks only for days in the guild, a Coleweight place, or both. It reads nothing from the Hypixel API, so the days count from the join dates that Hybridge already has. When a member leaves, Hybridge deletes their join date. If it then misses that they come back, they get no rank by days until it reads the guild again, for example when an admin opens the Automatic ranks page.
- A rank that asks for a SkyBlock level or guild experience, also next to other conditions, comes only from [`nextrank`](commands.md#commands). The daily run still promotes the members of such a rank to a higher rank that it gives.
- The daily run can't give a rank whose place in the guild Hybridge doesn't know, because nobody holds it. The log channel then gets one alert, and opening the Automatic ranks page makes Hybridge read the ranks.
- After a rename, Hypixel's member list can show the old name until the member logs in again. The daily run then leaves out that member, and the log channel gets one alert with the name. The first daily run after the list shows the new name checks them again.

With `coleweight.enabled`, players can use [`coleweight`](commands.md#coleweight), the card of a join request can show the player's Coleweight and its place on ninjune.dev, and the settings below work.

The card of a [join request](commands.md#join-requests) shows other values when the guild has a requirement, which is `joining.min_level` or `joining.max_coleweight_place`. With one or both, the card compares the player only with them, and Hybridge looks up only these values. Without one, the card shows the SkyBlock level, the Coleweight with its place, and the skill average. The level and the average need a Hypixel API key, and the Coleweight needs `coleweight.enabled`.

- `joining.max_coleweight_place` is the lowest Coleweight place that auto-accept and the waitlist take, so `5000` takes the top 5,000. Auto-accept leaves a player to the officers when they are not in that top, their SkyBlock API is hidden, or no answer comes within 3 seconds.
- On the Automatic ranks page, a rank can ask for a Coleweight place in the top 5,000, or in a smaller top such as the top 100. Hybridge reads the place of each member on the ladder once a day, one at a time. A member whose place it can't read gets no promotion from that daily run.

  If ninjune.dev has no Coleweight for a member, they stay at their rank and lose nothing. The log channel gets one alert about them. It can come again after a restart, and after a daily run that could read their place or didn't need it, for example because they had left.

- `coleweight.leaderboards` turns on the [leaderboards of the guild](commands.md#coleweight). Hybridge then reads every member once a day. It works only while `coleweight.enabled` is `true`. [Competitions](commands.md#competitions) need both, so turning one of them off cancels the running and the planned ones, and only `/config` asks before that.
- With `auto_ranks.demote_lost_place`, automatic ranks also demote a member who no longer meets the Coleweight place of their rank, or who hides their SkyBlock API. The member keeps the rank for 7 days, and two daily runs in a row with the place met end this grace period. After it, they move to the next lower rank whose place they meet, or down one rank while their API is hidden. A linked member gets a DM about it, and the officers get a notice.

  No other condition demotes. Right before a demotion, Hybridge reads the member's place once more, so a place that came back in time counts. A rank that an officer gave by hand counts only once the member meets its place. The switch on the Automatic ranks page first shows who is below their place, and a variable turns the setting on without that preview.

  A demotion waits while it could skip a rank whose place in the guild Hybridge doesn't know, because nobody holds it. Hybridge learns the order of all ranks from the Hypixel API, for example when an admin opens the Automatic ranks page, and keeps it. While a demotion waits, the log channel gets one alert, and the Automatic ranks page says so.

  After you move a rank in the game, open the Automatic ranks page an hour later, because Hybridge can't notice the new order by itself and keeps each answer about the guild for an hour.

While `coleweight.enabled` is `false`, auto-accept with a minimum Coleweight place leaves every request to the officers, and the waitlist takes sign-ups unchecked. Nobody moves up to a rank that asks for a Coleweight place, and nobody loses one. The Joining page and the Automatic ranks page say so.

With `commands.8ball_answers`, a guild adds its own answers to the 12 of [`8ball`](commands.md#fun-commands). The variable has a `|` between the answers. There can be 25, each without a link and with at most 90 letters, where letters such as é, and emojis, count as more than one. Each must show something in the game, so Hybridge refuses a `§` alone.

With `commands.auction_prices`, players can use [`ah`](commands.md#prices), whose prices come from the service at `lowest_bins.url`. An address of your own has to answer like [lowestbins](https://github.com/Tricked-dev/lowestbins): a JSON object with the price of each item ID.

With `commands.networth`, players can use [`!networth`](commands.md#networth), whose prices come from a file on GitHub.

The setting `hypixel_news.fishing_festival` announces only the regular festival of Marina's perk, and not one that Jerry's Perkpocalypse or Foxy's Extra Event brings.

## The Discord server of the bridge

The server where `/config` first opens becomes the bridge's server. Hybridge refuses `/config`, slash commands, and buttons from any other server.

### Move to another server

1. On the Bridge page of `/config`, press Move to another server, and then press Move.
2. Run `/config` in the new server.

Hybridge forgets the old server as soon as you press Move. It also clears what belongs to that server: the channels and roles that `/config` set, the role permissions, the sign-up message of the waitlist, and the link message. The old messages then show that they are closed. A competition goes on, and its card comes again in the new guild channel.

The button is missing if a variable decides the server:

- With `HYBRIDGE__DISCORD__GUILD_CHANNEL`, the bridge stays on the server of that channel.
- With `HYBRIDGE__DISCORD__SERVER`, the bridge stays on the server with that ID, and no other server can take over.

### When the bot is removed

If the bot is removed from the bridge's server, Hybridge keeps the settings and does nothing on Discord until the bot is back. Invite the bot to the same server again, and everything works as before. An outage of the Discord server does not count as a removal.

While the bot is not in the bridge's server, the first `/config` in another server moves the bridge there and clears the same settings as a move, unless `HYBRIDGE__DISCORD__SERVER` names the server.

## Private messages to the bridge account

Hypixel lets a player choose who can send them private messages. While the bridge account's Private Message Privacy has another value than None, Hypixel refuses private messages to it from some players. An admin can set it to None without logging in to the account:

1. On the Bridge page of `/config`, press Allow beside "Let anyone message the bridge account".
2. Read the warning, and then press Allow.

The warning says: "The bridge account leaves Limbo, opens a menu in a lobby, and clicks in it. Hypixel has published no permission for this. It can lead to a ban of the account."

The result shows in the private answer to your press and in the audit log. Until the account is back in Limbo, guild commands wait, and one that waits for 15 seconds fails. Guild chat goes on.
