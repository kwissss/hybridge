# Commands

A command with a `!` in the table works only with the prefix, in the game and in the bridge channels, for example `!level PolarBlunk`. These commands look up public data, such as a SkyBlock profile, or work out a sum, so the players in the game and the members on Discord both see the answer.

Each other command is a slash command on Discord. One without a `/` in the table also works with the prefix, in the same places, for example `!online`. `invite` takes the prefix too, but only in the bridge channels.

With the prefix, many commands also take other names that players know, for example `!trophy` for `!trophyfish`.

While the bridge account is muted or outside the guild, a command with the prefix from a bridge channel gets its answer there only. With `relay.only_linked`, so does the command of a member without a linked account.

Anything after the arguments of a command, such as `x7f` or dots in `!skills PolarBlunk x7f ....`, is ignored, because Hypixel refuses a message that repeats the last one. `help` takes one word, or two for `!help dice stats`, and ignores the rest too, except for the number of a page, such as `!help skyblock 2`. A question for `8ball`, the options of `pick`, a name that can have several words, such as an item or a guild, the family of `bestiary` and its page, the pet of `pet`, the crop of `garden`, the item of `collection` or `sack`, the sum of `calc`, the rank of `invite`, and the reason of `inactivity` keep every word that follows.

`me` in place of a player's name stands for you, for example `!collection me Mithril` or `!skills me farming`. It works in each command that shows a player's SkyBlock data, and in `nextrank`, `/requirements`, `dice stats`, and `balance`. On Discord, it needs a linked account. `!seen`, `!guildof`, `boop`, `boo`, `pay`, `/link`, and the commands of officers and admins don't take it.

On Discord, a tag of a member with a linked account works in place of a player's name, for example `!skills @Alex farming`. It works in each command with the prefix, and in `/requirements`, `/invite`, `/accept`, `/unban`, `/inactivity`, `/back`, and `/unlink`. The other slash commands take no tag. Discord notifies the member whom you tag.

Officers and admins can also type a player's UUID in place of the name, with or without dashes. It works in `invite`, `/accept`, `/kick`, `/ban`, `/unban`, `/mute`, `/unmute`, `/promote`, `/demote`, and `/setrank`, and in the form of the Bans page. The answers and the audit entries show the player's name.

`help` shows the commands of a category in one line of the game when they fit. A longer list ends with the command for its next page. On Discord, a page holds up to 20 commands, and a longer list has the buttons Previous and Next. A page after the last one shows the last page.

`!help guild` lists the Guild commands, and `!help !guild` explains the command `!guild`.

| Command                                                                                                                       | What it does                                                                                                                            |
| ----------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `!level [player] [profile]`                                                                                                   | shows a SkyBlock level                                                                                                                  |
| `!sb [player] [profile]`                                                                                                      | shows a player's main levels [in one line](#main-levels) (`!stats` works too)                                                           |
| `!profiles [player]`                                                                                                          | lists a player's [profiles](#profiles) with their SkyBlock levels                                                                       |
| `!skills <player> [skill] [profile]`, `!catacombs <player> [class or floor] [profile]`, `!slayer <player> [slayer] [profile]` | shows skills, Catacombs, or slayer levels                                                                                               |
| `!bestiary [player]`, `!bestiary <player> <family>`                                                                           | shows a player's [bestiary milestone](#bestiary), or the kills and deaths of a family or area                                           |
| `!f1 [player] [profile]` to `!f7 [player] [profile]`, `!m1 [player] [profile]` to `!m7 [player] [profile]`                    | shows the completions and the fastest times of a dungeon floor                                                                          |
| `!pb [player] [floor] [profile]`                                                                                              | shows the same for the highest floor that a player completed, or for one [floor](#best-times)                                           |
| `!kuudra [player] [profile]`, `!trophyfish [player] [profile]`, `!essence [player] [profile]`                                 | shows Kuudra runs, trophy fish, or essence                                                                                              |
| `!lastrun [player] [profile]`                                                                                                 | shows a player's [last](#last-run) dungeon or Kuudra run, who was with them, and when it ended                                          |
| `!purse [player] [profile]`                                                                                                   | shows the coins in the purse, the bank, and the personal bank                                                                           |
| `!networth [player] [profile]`                                                                                                | shows what a player's items, pets, and coins are [worth](#networth)                                                                     |
| `!museum [player] [profile]`                                                                                                  | shows how many items a player donated to the museum, and what they are worth                                                            |
| `!collection <player> <item>`                                                                                                 | shows the tier of a [collection](#collections) and how much of the item the player collected                                            |
| `!sack <player> <item>`                                                                                                       | shows how much of an item a player has in their [sacks](#sacks)                                                                         |
| `!deaths [player] [profile]`                                                                                                  | shows how often a player died, and the five most frequent causes                                                                        |
| `!kills [player] [profile]`                                                                                                   | shows how many mobs a player killed, and the five that they killed most                                                                 |
| `!damage [player] [profile]`                                                                                                  | shows the highest hit and the highest critical hit of a player                                                                          |
| `!ap [player] [profile]`                                                                                                      | shows the highest Accessory Power that a player ever had, the selected power, and the tuning (`!mp` works too)                          |
| `!diana [player] [profile]`                                                                                                   | shows how many burrows a player dug, the finished chains, and the kills of Inquisitors, King Minos, Manticores, and Sphinxes            |
| `!dragons [player] [profile]`                                                                                                 | shows how many Summoning Eyes a player placed, for how many dragons, and the most damage to one                                         |
| `!gifts [player] [profile]`                                                                                                   | shows how many gifts a player gave and received                                                                                         |
| `!fairysouls [player] [profile]`                                                                                              | shows how many Fairy Souls a player found                                                                                               |
| `!chocolate [player] [profile]`                                                                                               | shows the prestige of a player's Chocolate Factory, the all-time chocolate, and the unique rabbits                                      |
| `!pet [player] [pet] [profile]`                                                                                               | shows the [pet](#pets) that a player has out, or the best one of a kind, with its level, its rarity, and the item that it holds         |
| `!dojo [player] [profile]`                                                                                                    | shows the total score in the Dojo on the Crimson Isle, and the score of each test                                                       |
| `!faction [player] [profile]`                                                                                                 | shows the faction of the Crimson Isle that a player joined, and the reputation with both factions                                       |
| `!rift [player] [profile]`                                                                                                    | shows a player's Timecharms, Enigma Souls, and all Motes that they earned                                                               |
| `!fishing [player] [profile]`, `!safari [player] [profile]`                                                                   | shows catches, sea creatures, treasure catches by type, and trophy frogs, or the critters caught in the Critter Safari                  |
| `!minions [player] [profile]`                                                                                                 | shows how many different minions a player's co-op crafted, its minion slots, and when the next one comes                                |
| `!garden [player] [crop] [profile]`                                                                                           | shows the level of a [Garden](#garden) and how many visitors it served, or the harvest of one crop                                      |
| `!jacob [player] [profile]`                                                                                                   | shows how many of Jacob's Farming Contests a player joined, their medals, and on how many crops they got the best three                 |
| `!shards [player] [profile]`, `!traps [player] [profile]`                                                                     | shows the different shards, the attributes, and the fusions, or the [Huntraps](#huntraps) that a player has out                         |
| `!powder [player] [profile]`, `!powder <player> <type> [profile]`                                                             | shows how much [powder](#mining) a player has in all, or one type                                                                       |
| `!hotm [player] [profile]`                                                                                                    | shows the Heart of the Mountain level, Core of the Mountain, and the pickaxe ability                                                    |
| `!nucleus [player] [profile]`, `!corpses [player] [profile]`                                                                  | shows Crystal Nucleus runs and [Mines of Divan treasures](#mining), or the looted corpses and the entered mineshafts                    |
| `!scatha [player] [profile]`                                                                                                  | shows how many Stoneworms and Scathas a player killed, and the share of Scathas                                                         |
| `!commissions [player]`                                                                                                       | shows how many [commissions](#mining) a player did, over all their profiles                                                             |
| `!ores [player] [profile]`, `!fossils [player] [profile]`                                                                     | shows the [mined ores](#mining), or the donated fossils, the missing ones, and the fossil dust                                          |
| `!hotf [player] [profile]`                                                                                                    | shows the Heart of the Forest level, Center of the Forest, and the Whispers                                                             |
| `!trees [player] [profile]`                                                                                                   | shows the Tree Gifts of each tree                                                                                                       |
| `!forge [player] [profile]`                                                                                                   | shows what a player has in the [Forge](#mining), and when each item is ready                                                            |
| `!fetchur`                                                                                                                    | shows which item Fetchur wants today, and when the next one comes                                                                       |
| `coleweight [player]`                                                                                                         | shows a player's Coleweight, their place on the public leaderboard, and their percentile                                                |
| `coleweighttop [period]`                                                                                                      | ranks the guild by Coleweight, or by the gain of 7 or 30 days, while an admin has the leaderboards on                                   |
| `competition [action]`                                                                                                        | shows the standings of the guild competition, while an admin has the leaderboards on. `join` signs you up, and `leave` signs you off    |
| `online [rank] [count]`                                                                                                       | lists the online guild members on Discord, in the guild channel for the prefix in the game, and tells the game only how many are online |
| `!seen <player>`                                                                                                              | shows if a player is online on Hypixel and in which game, or when they logged out                                                       |
| `!guildof <player>`                                                                                                           | shows which guild a player is in, with their rank there, the number of members, and when they joined                                    |
| `!guild <name>`                                                                                                               | shows a guild by its name, with the number of members, the Guild Master, and when it was created                                        |
| `/list`                                                                                                                       | lists every guild member by rank                                                                                                        |
| `!gexp [player]`                                                                                                              | shows how much guild experience a guild member earned in 7 days                                                                         |
| `nextrank [player]`                                                                                                           | shows what a guild member needs for the next rank from automatic ranks, and promotes them when they have it                             |
| `/requirements [player]`                                                                                                      | checks a player against the guild's [requirements](#requirements), and only you see the answer                                          |
| `!mayor`                                                                                                                      | shows SkyBlock's mayor and minister with their perks                                                                                    |
| `!nextmayor`                                                                                                                  | shows who leads the vote for the next mayor, their perks, when voting opens or ends, and when Derpy or Jerry runs next                  |
| `!events`                                                                                                                     | shows which SkyBlock events run now or start in the next 24 hours                                                                       |
| `!bingo [player]`                                                                                                             | shows how many Bingo points a player has, and their goals in the current event or the last one                                          |
| `!firesale`                                                                                                                   | shows what the current Fire Sale sells and when it ends, or the next one                                                                |
| `!weather [island]`                                                                                                           | shows when mild and extreme [weather](#weather) comes, or its bonuses on an island                                                      |
| `boop <player>`                                                                                                               | boops a player on Hypixel                                                                                                               |
| `boo <player>`                                                                                                                | boos a player on Hypixel, only in the Halloween season                                                                                  |
| `8ball <question>`                                                                                                            | answers a question like a magic 8ball                                                                                                   |
| `coinflip`                                                                                                                    | flips a coin                                                                                                                            |
| `dice [high]`                                                                                                                 | rolls SkyBlock's Archfiend Dice, or the High Class one                                                                                  |
| `pick <options>`                                                                                                              | picks one of your options                                                                                                               |
| `dicestats [player]`, `dicetop`                                                                                               | shows a player's dice stats, or who won the most coins with the dice                                                                    |
| `!calc <sum>`                                                                                                                 | works out a [sum](#calculator), such as `!calc 64 * 2.5m`                                                                               |
| `balance [player]`, `baltop`                                                                                                  | shows how many chips a player has, or who has the most                                                                                  |
| `daily`                                                                                                                       | gives chips once a day, and more for each day in a row                                                                                  |
| `pay <player> <amount>`                                                                                                       | gives some of your chips to another player                                                                                              |
| `bet <game> <amount>`                                                                                                         | bets chips on a coin flip with `flip`, or on the High Class dice with `high`                                                            |
| `slots <amount>`                                                                                                              | bets chips on the slots                                                                                                                 |
| `status`                                                                                                                      | shows the connections, the uptime, and the version                                                                                      |
| `help [command]`                                                                                                              | lists the commands, or explains one command or one category, such as `!help bz` or `!help fun`                                          |
| `/config [area]`                                                                                                              | opens the settings panel, for officers, admins, and members with Manage Server                                                          |
| `/reconnect`                                                                                                                  | starts a new Minecraft session, or ends the wait for the next try, for admins                                                           |
| `/logout`                                                                                                                     | logs the bridge account out, for admins                                                                                                 |
| `/mute`, `/unmute`, `/invite`, `/kick`, `/promote`, `/demote`, `/setrank`                                                     | runs the guild command, for officers                                                                                                    |
| `/accept <player>`                                                                                                            | accepts a join request, for officers                                                                                                    |
| `/ban <player> <reason> [duration]`, `/unban <player>`                                                                        | bans or unbans a player, for officers                                                                                                   |
| `/join <guild>`, `/leave`                                                                                                     | joins or leaves a guild, for admins                                                                                                     |
| `/guildinfo`, `/quest`, `/top [period]`, `/member <player>`                                                                   | shows guild information                                                                                                                 |
| `/history`, `/log`, `/slow`                                                                                                   | shows the guild history or the audit log, or turns slow chat on or off, for officers                                                    |
| `/link [player]`, `/unlink`                                                                                                   | links or unlinks your Minecraft account; an admin can unlink another player                                                             |
| `inactivity <duration> [reason]`, `back [player]`                                                                             | starts or ends an [inactivity notice](#inactivity-notices); an officer can also do this for another player                              |
| `!bz <item>`, `!ah <item>`                                                                                                    | shows what an item costs on the bazaar, or its lowest BIN on the auction house                                                          |
| `/forcelink <member> <player>`                                                                                                | links a member without proof, for admins                                                                                                |

In `!nextmayor`, the leader shows all perks, and the second candidate shows the one perk that they would bring as minister. Derpy and Jerry can't be minister, and have no minister when they win. When not everything fits in the line of the game, a bridge channel shows it all.

For `!nextmayor`, the time until Derpy or Jerry runs is a forecast from the SkyBlock calendar, because Hypixel's API doesn't give it. Either of them can still lose the election. The times of `!events` come from the same calendar. It leaves out events that need a perk of the mayor, such as the Fishing Festival.

`!bingo` adds up the points of all Bingo events that the player took part in: `Steve has 310 Bingo points from 14 events, and 17 of 20 goals in the current one.` The goals are the player's own, without those of the whole community. After an event, the answer shows the goals of the last one, if the player took part, until Hypixel lists the next event. From then until the next event starts, and while Hypixel gives no data about the event, the answer has only the points.

In `!firesale`, the number of an item is its full stock, and the answer doesn't say how many are left. When not all items fit in the line of the game, a bridge channel shows them all.

`nextrank` promotes the member at once, to the highest rank whose conditions they meet. Any member can check another one. After a failed read, the value counts as unknown and gives no rank. The card on Discord then says why.

An admin can turn off the commands in the game with the setting `commands.in_game`. Players can still link their account with a code in guild chat then, but only Discord confirms the link.

A player can hide parts of their SkyBlock data, and a lookup then says which API is off. The player turns it on in the SkyBlock Menu under Settings, API Settings.

What an answer says about a player can be an hour old, so a new level or another selected profile can show late. `!seen`, `!guildof`, `!guild`, and a failed `/link <player>` are the exceptions. On Discord, an answer says how old its data is once that is 5 minutes or more.

Hybridge also stores what it read about a player, for 7 days if the host sets no other time. [Player history](operations.md#player-history) says what is in it.

A `(+N)` after a number says how much it went up in the last 7 days: `PolarBlunk (Apple) killed 412 (+1) Stoneworms`. It counts from the oldest answer of those days that Hybridge stored about the same profile, or about the player for `!commissions`. So for a player whom nobody looked up in that time, no number shows a gain, and after one lookup 2 days ago the gain covers 2 days.

Most commands about a player's stats show such gains. `!skills` needs a skill for that, and `!slayer` a boss. The coins of `!purse` and [`!networth`](#networth) can also go down, such as `(-120M)`.

A shortened number has a shortened gain: `1.2M (+350)`. In `!kills` and `!deaths`, only the total has a gain, and in `!museum` only the number of items. When the line gets too long for the game, only a bridge channel shows the gains. For `!trophyfish`, `!be` with a family without deaths, and `!collection` before the last tier, the game never shows the gain.

While Hypixel's API doesn't answer, a command that shows a player's stats from Hypixel shows the last data that Hybridge read about them, up to 24 hours old. The line in the game then ends with the age, for example `(5h old)`, and a bridge channel shows the time of the data. `!seen`, `!guildof`, `!guild`, `nextrank`, `/requirements`, and `/link <player>` don't do this. For this, Hybridge uses only the last few players that somebody looked up since it started, and not the player history.

`/link <player>` reads the Discord name from the player's Hypixel profile. When the name doesn't match, the answer says what to change, and its button Try again checks the same player again. Hybridge can read the profile again 5 minutes after the last read, and an earlier press shows that time.

`/link` without a name gives a code to type in guild chat, so a guild member doesn't have to wait for the profile. For a member with a link, it shows the linked account instead, with the buttons Link another account and Unlink. `/link <player>` doesn't replace another member's link: a guild member gets a code that moves it, and for anyone else, an admin changes it with `/forcelink`.

`!seen` works for any player on Hypixel. A player can hide their online status there, and `!seen` then says so. A guild member still shows as online while they are, because everyone in the guild sees that in the game. An answer can be 15 minutes old, and an "online" answer shows its age once it is 5 minutes old.

For an account that was last used in the first years of Hypixel, `!seen` gives the last login, because Hypixel stored no logouts then.

`!guildof` works for any player on Hypixel too, and an answer can be 15 minutes old. For a member of the bridge account's guild, Hybridge answers from what it knows. The answer leaves out a rank or a join date that Hybridge doesn't know yet.

`!guild` finds any guild on Hypixel, in upper or lower case, and an answer can be 15 minutes old. It leaves out the Guild Master when their name doesn't come within 3 seconds.

`!gexp` works for the members of the bridge account's guild and needs a Hypixel key. The guild data behind it can be an hour old, or up to a day old while Hypixel's API doesn't answer or an admin hasn't confirmed [another guild](setup.md#another-guild). Then the line in the game ends with the age, as for other stats.

## Pings from the game

`@` and a player's full name in guild chat or officer chat, such as `@Steve are you there?`, pings that player on Discord. It works for guild members with a linked account. `@everyone`, `@here`, and roles ping nobody, and neither does a name inside a link or inside code.

## Inactivity notices

`inactivity 2 weeks exams` tells the officers that you're away. The purge skips a member with a notice, and also for 3 days after the notice runs out or the member ends it with `back`. When a notice runs out, the member gets a DM with a button that sets a new one. After an officer removes a notice with `back <player>`, the purge can list the member at once.

An officer can set a notice for another player, by name or by tag, with the `player` of `/inactivity`. The player needs a linked account, and the longest time counts here too. The officer channel shows who set the notice, and the member can end it with `back`.

## Requirements

A guild can ask new players for a SkyBlock level and a Coleweight place, which an admin sets on the Joining page of `/config`. `/requirements` shows each requirement that is set beside the value of the player. Without a player, it checks your linked account.

When Hybridge can't check a requirement, the answer says why, for example that the player's SkyBlock API is hidden. An officer also sees when the player is banned from the guild.

## Join requests

When a player asks to join the guild and auto-accept doesn't take them, the officer channel gets a card. It compares the player with the requirements of the guild, and [which values it shows](configuration.md) depends on them. Below the divider, it shows what needs more attention, such as earlier kicks and the waitlist. The button SkyCrypt opens the player's page on that site.

Whoever may use `/accept` can press the buttons. Accept lets the player in, as `/accept` does. Deny closes the request only in Hybridge, and the log channel shows who pressed it. Hypixel and the player learn nothing of it, so the request runs out in the game after its 5 minutes.

A denied card keeps no button but SkyCrypt. An officer who changes their mind can still use `/accept` while the request runs. Deny is no ban, so the player can ask again and gets a new card.

## Profiles

`!profiles [player]` lists a player's profiles, such as `Steve has Apple 312 (selected, Ironman), Pear 145, Lime 12 (Stranded)`. The number is the SkyBlock level. The profile that the player last played comes first, and then the one with the highest level. A profile that the player left is not in the list.

A lookup answers about the selected profile. To ask about another one, put its name after the player: `!skills PolarBlunk pear` or `!skills PolarBlunk mining pear`. Except for a [floor before the player](#best-times), the first word is always the player, so `!level pear` looks up a player named pear. `!bestiary`, `!collection`, `!sack`, `!commissions`, `!gexp`, `!bingo`, and `coleweight` take no profile.

## Main levels

`!sb [player] [profile]` answers with a line such as `Steve (Apple) SkyBlock level 312, skill average 48.2, slayers 9/8/7/7/6/5, Catacombs 42.6, class average 41.2, 1,204 Accessory Power`. Each value is the one that its own command shows. The slayers are in the order of `!slayer`: Zombie, Spider, Wolf, Enderman, Blaze, and Vampire.

The line leaves out what the profile doesn't show, because the player turned off its API or never started it.

## Skills

For one skill at its highest level, such as `!skills PolarBlunk mining`, the level counts on with the overflow XP, such as 64.6. So Fishing can show level 55. The levels past 60 are not Hypixel's. The SkyBlock community agreed on the XP that each of them needs.

Farming and Taming stay at the level that the player unlocked until every level up to 60 is unlocked.

## Catacombs

`!catacombs` shows the Catacombs level with one decimal, which is rounded down. So 49.9 is a player shortly before level 50. The levels of the classes are whole.

Above level 50, the game counts on, and each level of the Catacombs or of a class costs 200,000,000 XP. `!catacombs` shows these levels, and its line then ends with `(counting overflow)`. For one class, it ends with the overflow XP.

`!catacombs PolarBlunk m7` gives the same answer as `!m7 PolarBlunk`. The first word is always the player, so your own runs are `!catacombs me m7`.

## Slayers

`!slayer` also takes the nicknames of a slayer after the player, such as `!slayer PolarBlunk eman`:

- **Zombie:** `rev`, `revenant`
- **Spider:** `tara`, `tarantula`
- **Wolf:** `sven`
- **Enderman:** `eman`, `voidgloom`
- **Blaze:** `inferno`
- **Vampire:** `vamp`, `riftstalker`

## Best times

`!pb Steve m7` and `!pb m7 Steve` give the same answer as `!m7 Steve`. Without a floor, `!pb` takes the highest one that the player completed: first from M7 down to M1, then from F7 down to F1.

`!pb m7` is about your own runs of M7. So for a player who is named M7, type the floor too, such as `!pb M7 f7`. After a floor, the name of a profile counts as the profile: `!pb m7 Mango` is about your own Mango profile. For a player who is named Mango, type the name first, as in `!pb Mango m7`.

## Last run

`!lastrun [player] [profile]` answers with the dungeon or Kuudra run that ended last, such as `Steve (Apple) ran M7 with Alex (Mage 50), Sam (Tank 48), 12m ago`. When the profile doesn't name each of the other players, the answer counts the rest, such as `with Sam (Tank 48) and 1 more`. When it names none of them, the answer leaves them out.

Hypixel can add a kind of run or a Kuudra tier that Hybridge doesn't know. When the last run is one of these, the answer says so and doesn't show an older run.

Hypixel removes runs from a profile at some point, so a player who played before can have no recent run.

## Bestiary

`!bestiary [player]` answers with the milestone that the player reached: one for each 10 tiers over all families. When the player didn't claim every reward yet, the last claimed milestone follows, for example `PolarBlunk (Apple) bestiary milestone 214, 210 claimed`. When Hybridge has no list of the mobs, or its list is too old, the answer shows only the last claimed milestone and ends with `counting claimed rewards`.

`!bestiary <player> <family>` (or `!be`) answers with how often the player killed a family of mobs, how often it killed them, and the kills per death: `!be PolarBlunk wiki tiki`. A bridge channel also shows the tier and the kills that are missing for the next one.

An area works in place of a family, such as `!be PolarBlunk lotus atoll`, and shows its families with the most kills first. The line in the game holds only as many as fit, and a page after the name shows the next ones: `!be PolarBlunk catacombs 2`. A bridge channel shows the command for the next page and how many families are left. A family has one page, so a number after its name is ignored.

The search is the one of [`bz`](#prices), and a family comes before an area: `end` finds the Enderman, and `the end` the area. Bat and Enderman are each the name of two families, so the answer shows the one with the most kills and its place.

The names come from the list of mobs of [NotEnoughUpdates](https://github.com/NotEnoughUpdates/NotEnoughUpdates-REPO), which Hybridge reads at most once a day. A mob that the list lacks can't be looked up. A death counts only when it's to a mob of the family, so a death to the totem of a Wiki Tiki doesn't count for the Wiki Tiki.

## Collections

`!collection <player> <item>` (or `!coll`) answers with the tier of a collection, the amount that the player collected, and the amount that the next tier needs: `!coll PolarBlunk mithril`. At the last tier, it shows only the amount. The search is the one of [`bz`](#prices), so `redsand` finds Red Sand.

A co-op shares its tiers, so what every member collected counts toward the next one. The amount is only the player's own, and a bridge channel also shows the total of the co-op. For some co-op members, such as one who left, Hypixel gives no collections. The total is not known then, so the bridge channel leaves it out.

The names and the tiers come from Hypixel. Hybridge reads them at most once a day, so a new collection can be missing for a day.

## Sacks

`!sack <player> <item>` (or `!sacks`) answers with how much of an item the player has in their sacks: `!sack PolarBlunk mithril`. The search is the one of [`bz`](#prices), so `ench mith` finds Enchanted Mithril, and a name that fits several items means one in the player's sacks first.

Hypixel gives the sacks only with the Inventory API. A player who never had a sack looks the same as one who turned it off, so both get the answer that it is off.

## Pets

`!pet [player] [pet] [profile]` answers with the pet that a player has out, such as `Steve (Apple) has a level 86 Legendary Tiger out, with a Dwarf Turtle Shelmet.` The rarity counts a Tier Boost, which raises a Legendary pet to Mythic only when it is a Bingo Pet.

The name of a pet after the player shows that pet, also when it is not out: `!pet Steve golden dragon` answers `Steve (Apple) has a level 187 Legendary Golden Dragon.` With several of a kind, it shows the one with the highest level, and between two with the same level the one with the higher rarity.

A part of a name is enough: `!pet Steve flying` finds the Flying Fish, and `gold drag` the Golden Dragon. When it fits several of the player's pets, a name that starts with your word comes first, and then the highest level counts.

Above the last level of the game, 100 or 200, Hybridge counts on with the overflow XP, and each level costs as much as the last one did. The answer shows both: `Steve (Apple) has a level 100 Legendary Tiger out (107 with overflow).`

Hypixel names no pet that is out both for a player without pets and for one who put the pet away, so both get the same answer.

## Garden

`!garden [player] [crop] [profile]` answers with the level of the profile's Garden, how many visitors it served, and how many different ones: `Steve (Apple) Garden level 12, 1,480 visitors served, 84 unique visitors`. The members of a co-op share the Garden, so they get the same numbers.

A crop after the player shows how much of it the Garden harvested: `!garden Steve wheat` answers `Steve (Apple) harvested 12.4M Wheat in the Garden, crop upgrade 7.` A word that names no crop is ignored.

The game stops at level 15. Hybridge counts on, and each level above 15 costs 10,000 XP, as much as each of the last five. The answer shows both: `Garden level 15 (18 with overflow)`.

## Huntraps

`!traps [player] [profile]` answers with the Huntraps that a player has out, the ready ones first: `Steve (Apple) 3 Huntraps out, Thyst ready, Thyst in 1h 20m, Silentdepth in 3h`. The line in the game holds as many as fit. A bridge channel shows all of them, with a live time for each one that is not ready. The data can be an hour old, or up to 24 hours while Hypixel doesn't answer, so a trap that was emptied or placed since then shows late.

## Mining

`!powder` counts the powder that a player holds and the powder that a reset of the Heart of the Mountain gives back. A reset doesn't give back the powder spent on Core of the Mountain, so that isn't counted. The types are `mithril`, `gemstone`, and `glacite`.

`!hotm` shows Core of the Mountain and the pickaxe ability of the skill tree slot that the player uses. For a profile from before the skill tree slots, it leaves out the ability.

`!nucleus` counts a run once all five crystals are placed. Hypixel counts the treasures of the Mines of Divan for all profiles of a player together, so they are the same on each profile. When Hypixel does not answer about them and Hybridge has no older data of them, the line has only the runs.

`!commissions` (or `!commission`, `!comms`, `!comm`) shows Hypixel's count for the player, which covers all their profiles. When Hypixel gives no count, the answer says that the player has done no mining commissions.

In `!ores`, today starts at midnight UTC. The count of today is followed by its ores by type: Gemstone, Mithril, and Glacite. The data can be an hour old, or up to 24 hours while Hypixel doesn't answer, so after midnight the count of today can be missing.

`!forge` starts with the items that are ready. When not all of them fit in the line of the game, it ends with how many are left, and a bridge channel shows them all. Quick Forge counts, and so does Molten Forge, the perk of Cole, for each item that started while the mayor or the minister had it.

`in at most` means that the item can be ready sooner. Hybridge knows the perks of the current mayor only, so an item from before their term shows this way. So does an item while Hypixel gives no mayor, while Jerry is the mayor, and on a profile from before the skill tree slots.

The times come from the item list of [NotEnoughUpdates](https://github.com/NotEnoughUpdates/NotEnoughUpdates-REPO), as Hybridge's version has them. For an item that is newer, the answer says when it started.

## Foraging

`!hotf` shows Center of the Forest of the skill tree slot that the player uses, and the Forest and Desert Whispers.

## Weather

Some public islands have weather for 20 minutes of each hour. Every third weather is extreme, with higher bonuses.

`!weather dwarven mines` answers with the weather that runs there now, or else the next extreme one, and its bonuses. A bridge channel shows the mild and the extreme one. The search for the island is the one of [`bz`](#prices), so `!weather dw` works too.

The times and the bonuses come from the [SkyBlock wiki](https://hypixelskyblock.minecraft.wiki/w/Weather), as Hybridge's version has them. Items that make weather stronger don't count.

## Prices

`bz` (or `bazaar`, `bazzar`) answers with the price of an instant buy and of an instant sale, as the first orders on the bazaar give them. Hypixel's tax is not taken off a sale. `none` stands for a side without orders.

`ah` (or `lbin`, `bin`, `lowestbin`) answers with the lowest BIN, the cheapest "Buy It Now" auction of an item. The price is that of the cheapest one, so stars, reforges, and enchantments don't count.

An item needs only the starts of the words of its name, in their order: `!bz e dia block` finds the Enchanted Diamond Block. A small typo, `VII` for `7`, and a few nicknames such as `hype` work too. The answer always shows the full name.

A pet has its rarity in its name, such as `!ah legendary black cat pet`. When a pet and a skin match equally well, the answer is the pet. An item that Hypixel gives no name, such as a helmet skin, has the words of its ID as its name.

The answer shortens the prices, such as `13.3M`. Prices can be a minute old, and those of the auction house also as old as the service's own table. Neither command needs a Hypixel key.

The lowest BINs come from [lowestbins](https://github.com/Tricked-dev/lowestbins), an open source service of someone else at lb.tricked.dev, and not a part of Hybridge. Hybridge always asks it for the whole table. To run the service yourself, set its address with `HYBRIDGE__LOWEST_BINS__URL`.

An admin turns off `ah` with the setting `commands.auction_prices`, on the Commands page of `/config`.

## Networth

`!networth [player] [profile]` (or `!nw`) answers with what everything on the player's selected profile, or on the named one, is worth, for example `PolarBlunk (Apple) networth 12.4B, purse 3.9B, bank 1B`. The total counts the items, the pets, the sacks, the essence, the museum, the purse, the bank, and the personal bank. Soulbound items and cosmetics count too. An item without a price counts as 0.

A bridge channel also shows the networth without cosmetics, such as skins, dyes, and runes. The line in the game has no room for it.

The line also shows how the numbers changed in the last 7 days, for example `PolarBlunk (Apple) networth 12.4B (+310M), purse 3.9B (-120M), bank 1B`. The networth moves with the item prices, so it can change while the player does nothing. It is only compared with an older one that counted the bank and the museum in the same way. Coins that are hidden now, or were hidden then, show no change.

A player can hide parts of the profile in the game, and the line says what is missing:

- `bank hidden` and `museum hidden` mean that the total leaves them out. A museum that the player never used also shows as hidden, because Hypixel gives the same answer for both. `!museum` then says `No museum found`.
- `museum not available` means that Hypixel didn't answer and Hybridge has no older data of the museum, so the total leaves it out.
- Without the Inventory API, there is no total.

The calculation is that of [skyhelper-networth](https://github.com/Altpapier/SkyHelper-Networth), and its prices come from [SkyHelper](https://github.com/SkyHelperBot/Prices). Neither is a part of Hybridge. Hybridge reads the prices at most every 5 minutes, and Hypixel's list of items once a day. A profile and its museum can be an hour old, or up to 24 hours while Hypixel doesn't answer.

An admin turns the command off with the setting `commands.networth`, on the Commands page of `/config`.

## Coleweight

`coleweight` (or `cw`) answers with a player's Coleweight, a weight for mining, and with their place and percentile on the public leaderboard of [ninjune.dev](https://ninjune.dev). The card on Discord also shows how much of the weight comes from mining experience, powder, collections, and the rest. The service of someone else at ninjune.dev works all of this out, and Hybridge shows it as it is.

The weight is the one of the profile that the answer names, and the Coleweight place can come from another profile of the player. The answer in the game rounds a weight from 100 on to a whole number, and the card on Discord shows it in full. In the game and in a bridge channel, a percentile below 1% is left out, because the place alone says enough there. The card always shows it.

A player whose SkyBlock API is hidden has no Coleweight. To show it, the player turns on Skills and Collections in the SkyBlock Menu under Settings, API Settings.

ninjune.dev can also have no Coleweight for a player, for example when their SkyBlock profiles are gone. It gives no cause, so Hybridge only says that there is none.

`nextrank` shows the Coleweight place that the next rank asks for, and the Coleweight that is missing for it. A member who lost the Coleweight place of their rank also sees how long they keep the rank.

`nextrank` leaves the missing Coleweight out when Hybridge can't read the public leaderboard of ninjune.dev, and for a player below place 5,000, unless ninjune.dev lists exactly one profile for them, because the weight and the place may then belong to different profiles.

`cw top` (or `/coleweighttop`) ranks the guild by Coleweight, and `cw week` and `cw month` rank it by what each member gained in the last 7 or 30 days. The game shows the first five, and Discord the first ten with a "Full standings" button for the rest. Only `/coleweight` finds a player whose name is one of these words.

While the leaderboards are on, `coleweight` also shows what a guild member gained in 7 days, and the purge list shows the 30 days. A member with less history shows the days behind the gain, such as `12.5 in 3 days`, or `+12.5 (3d)` in the line of `cw week`. A gain of 0 shows only on the card of `coleweight`, and its line in the game and in a bridge channel leaves it out. The gain counts every profile that the daily reads saw, so it can be higher than the weight that `coleweight` shows for one profile.

For this, Hybridge reads every member once a day, and automatic ranks use the same reads. A gain is the rise above the highest weight of the same profile, so the first read counts nothing. Neither does a time outside the guild, nor the time around a change of what the service counts. The gains of each day stay for 365 days, and for 30 days after a member leaves.

The leaderboards are off until an admin turns on `coleweight.leaderboards`, on the Commands page of `/config`. Turning them off keeps the history.

An admin turns all of this off with the setting `coleweight.enabled`, on the Commands page of `/config`.

## Competitions

An admin plans a competition on the Competitions page of `/config`, with a name, a first day, a last day, and optionally a last day to sign up. It runs for whole days in UTC, and the last day counts in full. Whoever gains the most Coleweight wins, and there are no prizes. Competitions need the [leaderboards](#coleweight).

`competition join` (or `comp join`) signs you up, and `competition leave` signs you off. You can sign up until the end, or until the last day to sign up when the admin set one, and your gain counts from the start. The buttons and the command on Discord need a linked account.

The buttons on a card act on the competition of that card. `join` acts on the running competition, or on the next one when the running one takes no more sign-ups. When you signed up for two, `leave` acts on the earlier one, but first on one that you can still join again.

`competition` shows the standings, and between competitions the next one or the last result. The line in the game shows up to 5 players, or up to 3 of a result. The card shows the first 10, and its "Full standings" button opens the whole list for you alone, at your own place. The card of a result also says how many members Hybridge couldn't read at the end, because the line in the game can leave that out.

While a competition runs, its card in the guild channel shows the first 3. The standings follow the daily read of the members, so they don't move during the day.

The result comes within an hour after the last day. When Hybridge can't read a member then, their last good read counts, and the result says so.

Hybridge can't tell collections that somebody saved up before the start, such as those of minions, from mining. They count as a gain when the player collects them.

A member who leaves the guild is off the standings until they come back. Until its start, an admin can change the name and the days of a competition. After it, the last day can only move to a later one, and the last day to sign up can still change. An admin can cancel a competition at any time, and a result stays for 365 days.

With the "Players" button of a competition on the Competitions page, an admin can remove a player until the result, also a guild member who isn't signed up. The player is off the standings and can't sign up, until an admin lets them back. That also brings back a sign-up from before the removal.

## Fun commands

`8ball`, `coinflip`, `dice`, and `pick` are for fun, and nobody wins or pays real coins. `pick` takes two or more options with commas between them, such as `!pick Dungeons, Slayer`. Without a comma, each word is an option.

A guild can add its own answers to the 12 of `8ball`. An admin writes them on the Commands page of `/config`, one per line.

Hybridge counts the rolls of `dice` for each Minecraft account and works out what they would win or lose in SkyBlock. `!dice stats [player]` or `/dicestats` shows this for one player, and `!dice top` or `/dicetop` shows the best players, also those outside the guild. A player needs 10 rolls for a place there. Rolls on Discord count only for members who linked their Minecraft account.

A 6 or a 7 is a win. When the roll counts, the line of a 6 says how it came: on the player's first roll, right after other wins, or after how many rolls without a win. The line of a 7 says which Archfiend Dye of the player it is and how many rolls on both dice it took, and also when it came right after other wins.

The fun commands are on until an admin turns them off with the setting `commands.fun`, on the Commands page of `/config`. It doesn't turn off `!calc`.

## Calculator

`!calc <sum>` works out a sum, such as `!calc 64 * 2.5m`, which gives `64 * 2.5m = 160,000,000`. It takes `+`, `-`, `*` or `x`, `/`, and brackets. A number can end with `k`, `m`, `b`, or `t` for a thousand, a million, a billion, or a trillion.

The result has at most two decimals. When the sum and the result don't fit in one line of the game, the answer is only the result. A result must be smaller than a quadrillion (1,000,000,000,000,000).

## Chips

Chips are play money for everyone who can use a bridge channel, also players outside the guild. Nobody can buy them, sell them, or trade them for coins, items, or real money. They are off until an admin turns them on with the setting `chips.enabled`, on the Chips page of `/config`.

Everyone starts with 500 chips. A guild member gets 100 more for each hour in the game, which Hybridge counts from the logins and logouts that it sees, so time while it is not connected pays nothing. While it pays, it also reads the member list once an hour, so a member whose logout it missed gets chips for about an hour at most.

`daily` gives 250 chips once a day, and 50 more for each day in a row, up to 500. A new day starts at midnight UTC.

An amount is a whole number, such as `250` or `1,000`, or `all`. A member on Discord needs a linked Minecraft account.

`pay` works for every player except yourself and the bridge account. Nobody can pay while that account is logged out. A player whose last payment still waits for Mojang to find the name can't make another one until it is done.

`baltop` shows the players with the most chips, also those outside the guild. It holds only players who have earned or used chips, so a player who still has the 500 from the start may not be on it. A player who leaves the guild keeps their chips and their place.

- `bet flip` is a coin flip, and heads wins as many chips as the bet.
- `bet high` rolls the High Class Archfiend Dice. A 6 returns 14 times the bet, and a 7 returns 50 times the bet.
- `slots` spins three reels. Two of one symbol give the bet back, and three return 5 times the bet for Coal, 10 for Iron, 15 for Gold, 20 for Redstone, 25 for Emerald, and 40 for Diamond.

Over many bets, `bet flip` returns all the chips, and the other two return about 95% of them.

## Raw commands

With `HYBRIDGE__DEBUG__RAW_COMMANDS=true`, admins also have `/raw <line>`. It sends any line into the game, such as `/raw g online`, and shows the lines that came back in the next 2 seconds. An admin can then also disband the guild or give it away, so use it only on a test install.

## Permissions

Officers and admins are the members with the roles in the settings `discord.officer_roles` and `discord.admin_roles`. The variable `HYBRIDGE__DISCORD__ADMIN_USERS` makes single members admins by their Discord user IDs, without a role. Command permissions in `/config` turn single officer commands on or off for a Discord role, and can also give a role `/forcelink`.

On the Limits page of `/config`, an admin can make a kick, a ban, or a demotion wait until another officer or an admin approves it. Then one officer account alone cannot kick, ban, or demote anyone. The officer channel, or else the log channel, gets a card with Approve and Deny, which later shows how the request ended. A request ends after 24 hours without an answer, or when Hybridge restarts.

`/ban` on a guild member asks the officer whether to kick them. If nobody answers within a minute, the officer channel, or else the log channel, gets a card with a Kick button, which stays until the player leaves the guild or the ban ends. After a ban that needed an approval, Hybridge asks nothing and posts this card at once, or after the next member list.
