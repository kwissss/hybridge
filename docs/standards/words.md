# Words that players and admins see

These rules cover every text that someone reads on Discord or in the game: panel pages, cards, command answers, in-game lines, alerts, and errors. `docs/standards/answers.md` adds the format of in-game answers.

## Rules

1. Say what a thing is, or what to do, in the fewest plain words. Write for a player who is 10 years old and plays every day.
2. One idea for each line. A label is a short noun. When the label alone is unclear, add a description.
3. Explain nothing that the reader can already see or already knows. A page for admins does not tell admins what admins can do.
4. Write as a person in a Discord server writes. Contractions such as "can't" and "doesn't" are fine.
5. Avoid the habits of generated text:
   - Two sentences that mirror each other, such as "Officers need approval. Admins need no approval."
   - A tail that says what something does not have, such as "Admins have no limit."
   - A description that repeats its label.
   - A list of three where one or two words say it.
6. An error says what went wrong and what to do next, in one or two short sentences. The next step works in each case that shows the text, also in a log line. A log line can leave the step out.
7. The same thing has the same name everywhere, and the name comes from `GLOSSARY.md`.
8. Each setting and each action of a page is a section: its name, one line that says what it does, and its value or action on the button at the right. A click on the button changes the setting or runs the action. A page with many settings of one kind, such as the daily limits, can keep one shared row of buttons such as "Kicks: 10 a day", with one line above the row that explains the group. A menu cannot sit in a section, so a setting with a menu shows its name and line above the menu.
9. A setting that belongs to a switch shows right under the switch's row. Discord cannot indent a row, so its title starts with "↳ ", and its line starts with "For" and the switch's name, also when a variable sets it. The settings of the chat look belong to its menu in the same way, but the chat look has a page of its own, so their lines leave its name out and start with a capital letter.
10. Hypixel's text on Discord, such as a command answer, an alert that quotes Hypixel, a notice, or an unhandled line, leaves out the empty lines and the dashed divider lines that space it in the game. The bridge drops them where game text comes in, so no text on Discord needs to leave them out on its own. A title, such as "Guild Log (Page 1 of 1)", stays.

## Examples

| Before                                                                                                                   | After                                                                                                                                                                           |
| ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Members with these roles use officer or admin commands.                                                                  | Who can use officer and admin commands.                                                                                                                                         |
| Officer roles · officer chat and moderation                                                                              | **Officer roles** · Can moderate and see officer chat.                                                                                                                          |
| Each officer can kick, mute, and ban this often in 24 hours. Admins have no limit.                                       | How many times one officer can do each per day.                                                                                                                                 |
| Kicks · 10 a day · with /kick, then a "Change kicks" button                                                              | A "Kicks: 10 a day" button                                                                                                                                                      |
| A "Hypixel status: on" button                                                                                            | **Hypixel status** · Posts Hypixel outages and fixes. · with an "On" button at the right                                                                                        |
| A "Schedule MOTD" button                                                                                                 | **Schedule MOTD** · Shows a MOTD for a set time, then puts the old one back. · with a "Schedule" button at the right                                                            |
| **Minimum level** · Auto-accept takes only players at this SkyBlock level or higher.                                     | **↳ Minimum level** · For auto-accept: only players at this SkyBlock level or higher.                                                                                           |
| A plain "Waitlist is off until the bot can view and post in #channel." under the waitlist's menu                         | > ⚠️ **Waitlist is off** until the bot can view and post in #channel.                                                                                                           |
| **Guild channel**, then its menu                                                                                         | **Guild channel** · Guild chat shows here, and messages here go to the game. · then its menu                                                                                    |
| An officer's action waits in the officer channel until another officer or an admin approves it. Admins need no approval. | Needs a second officer's OK                                                                                                                                                     |
| Member · no conditions, so its members only move up                                                                      | Member · Start, with "needs a condition" on each rank above it that has none                                                                                                    |
| 🟢 Hypixel: Steve, as a status line of the panel                                                                         | 🟢 Connected to Hypixel as Steve. The "Back online" alert in the log channel is the exception: it shows one 🟢 line for each side, such as "🟢 Discord" and "🟢 Hypixel: Steve" |
| 🔴 Not relaying: no guild channel is set                                                                                 | 🔴 Guild chat is off: no guild channel is set                                                                                                                                   |
| Hypixel did not list the MOTD: You do not have a MOTD! Use /guild motd add to add one!                                   | The guild has no MOTD yet. Under it, a "Set MOTD" section with a "Set" button, which become "Edit MOTD" and "Edit" once the MOTD has lines                                      |
| ⚫ **Bob** · not seen yet                                                                                                | ⚫ Bob, with no last seen text until the bridge sees Bob online                                                                                                                 |
| 🟢 **Steve** · online now                                                                                                | 🟢 Steve, with only the rank headings of the member list in bold                                                                                                                |
| **Steve**, an online member in /list                                                                                     | 🟢 Steve, with a plain name as in the member list                                                                                                                               |
| **Alex** · Member · seen 2 months ago, in the purge list                                                                 | Alex · Member · seen 2 months ago, with plain names as in the member list                                                                                                       |
| **Alex** · Member → Officer, in the Automatic ranks preview                                                              | Alex · Member → Officer, with plain names as in the member list and the purge list                                                                                              |
| A "Pick a member" menu, and only a "Next" button on the first page                                                       | A "Pick a member on this page" menu, and "Previous" and "Next" on one row on every page, with "Previous" disabled on the first page and "Next" disabled on the last             |

## Chat look

The Chat look page under Chat starts with the "Chat look" menu. Under it, each setting of the look shows with "↳ " while it applies to the picked look, and hides otherwise. Each line of a menu is its label, then the name in the audit entry:

```text
Chat look
  Card · card
  Embed · embed
  As the player · as the player
↳ Head, for a card: The player's head on the card.
  No head · off
  Small, before the name · small
  Large, at the right · large
↳ Head, for an embed: The player's head before the name.
↳ Message, as the player: Plain text or a card.
  Text · text
  Card · card
↳ Time, for a card or an embed: When the player sent the message.
↳ Hypixel rank: Before the name, such as [MVP+].
↳ Guild rank: The tag after the name in guild chat.
↳ Color, for a card, an embed, or a card as the player: The color at the side.
  Hypixel rank's color · Hypixel rank
  Color of the + in MVP+ and MVP++ · + of MVP+
  Guild rank's color · guild rank
  No color · none
```

The Chat topic shows the page's section as "Look card · Hypixel rank off · Guild rank on". For the line "Guild > [MVP+] Steve [SWEAT]: hi" with both ranks and the time on, the looks show the player as follows. A member whose rank has no tag shows no guild rank.

```text
Card: **[MVP+] Steve**, then hi, then -# SWEAT · <t:1700000000:t>
Embed: [MVP+] Steve as the author, hi, and SWEAT in the footer beside the timestamp
As the player: hi, posted by [MVP+] Steve [SWEAT]
```

## Login notices

The Guild notifications page under Chat has the "Logins" menu, which picks how logins and logouts show. Each line of the menu is its label, then the name in the audit entry:

```text
Logins: Grouped fills one post for up to an hour. Latest only replaces a player's notice from the last hour.
  All logins and logouts · all
  Grouped in one post · grouped
  Only each player's latest · latest only
  Off · off
```

A login notice is small text with only the name in bold. A grouped one starts with the time, and a player without a head keeps a gap of the same width in its place. A single one has a green or red bar and no time, because Discord shows the time of the post:

```text
Grouped: -# <t:1700000000:t> <head> **Steve** joined.
Single: -# <head> **Steve** joined.
```

A notice about the bridge itself has the same small text and starts with the time. The online notice goes under the offline notice while that is the newest message:

```text
-# <t:1700000000:t> <offline mark> Bridge is offline.
-# <t:1700000060:t> <online mark> Bridge is online.
```

## Find a member

The Members page has a "Find a member" button under its menu and its Previous and Next buttons. The button opens a "Find a member" form with one field, "Name or part of a name". The bridge looks for that part in each member's Minecraft name, in any case. One match opens that member's card. Otherwise a line under the button says what matched, and a "Pick a member who matches" menu holds the first 25 matches. These are the texts:

```text
No member matches "Herobrine".
1 member matches "a".
2 members match "a".
30 members match "player". The menu shows the first 25. Type more of the name to find the other 5.
```

## The overview's title

While the bridge account is in a guild whose name the member list gave, the overview's title is the guild's name. One small line under it says what the panel is, then the guild's level, how big the guild is, with Hypixel's limit of 125 members, how many are online, and since when the guild exists, each after a "·". The level and the date come from the guild info, so until it comes, the line leaves them out. The date is a Discord timestamp, so each reader sees it in their own format. A later fact about the guild joins that line after another "·". The Discord server's icon shows beside the title. Outside a guild, or before the member list names the guild, the title is "Hybridge settings" with no line under it. The status card in the log channel keeps its own title. These are the texts:

```text
## Lunar Foxes
-# Hybridge settings · Level 54 · 75/125 members · 16 online · since <t:1743099240:D>
## Lunar Foxes
-# Hybridge settings · 75/125 members · 16 online
## Hybridge settings
```

## Problems on the panel

A problem is a sentence that starts with ⚠️ and puts its first words in bold. A page shows it as a block quote, such as "> ⚠️ **Role sync is off** until the bot has Manage Roles." Where a fix exists, the sentence says what to do. Under its title, the overview shows one status line for the connection to Hypixel and one for guild chat. A status line fits on one line of a phone screen. While it works, it is small grey text that starts with 🟢, such as "🟢 Connected to Hypixel as Steve" or "🟢 Guild chat goes to #channel". Otherwise it is normal text that starts with 🔴 and gives the reason, such as "🔴 Not connected to Hypixel" or "🔴 Guild chat is off: " and the reason. Until the required setup steps are done, the setup checklist shows in their place. While there is a problem, the next block lists each problem on its own line under a "**⚠️ NEEDS ATTENTION**" heading. A small divider sets each block apart. A disabled feature's sentence says what is off first, then what it needs, such as "Role sync is off until the bot has Manage Roles." Its page shows the sentence once, with what is off in bold. Only problems are quotes: a setting's description never is. A feature of one setting, such as nickname sync, shows it under that setting, and puts ⚠️ before the setting's title. A feature of the whole page, such as role sync on the Role sync page, shows it right under the page's title and description. So does a feature whose setting the reader does not see, such as the waitlist for an officer. While MOTD changes are off, the MOTD page also greys out its Set or Edit button and its Schedule button. For a permission in the game, the page adds who can grant it: "The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it." The overview and the status card list the same sentences without that addition, each after ↳ under the heading, except MOTD changes while no MOTD is scheduled, because then nothing waits for them, such as "↳ ⚠️ **Role sync is off** until the bot has Manage Roles." A feature that lacks a guild permission has a "Check again" button beside its sentence. The "Bridge status" card in the log channel shows the same status lines, and the same heading over the same sentences. The panel's accent is yellow while its page shows a problem, or while guild chat is off. These are the texts:

```text
The guild channel is off until the bot can view and post in #channel.
The officer channel is off until the bot can view and post in #channel.
Guild notifications are off until the bot can view and post in #channel.
The log channel is off until the bot can view and post in #channel.
Waitlist is off until the bot can view and post in #channel.
The guild channel is off because the channel was deleted. Pick a new one.
Role sync is off until the bot has Manage Roles.
Nickname sync is off until the bot has Manage Nicknames.
Posting as the player is off until the bot has Manage Webhooks in #channel.
The embed look is off until the bot has Embed Links in #channel.
The large head is off until the bot has Attach Files in #channel.
Auto-accept is off until the bridge account's rank has Invite members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
Waitlist is off until the bridge account's rank has Invite members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
Automatic ranks are off until the bridge account's rank has Change ranks. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
Kicking banned players is off until the bridge account's rank has Kick Members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
MOTD changes are off until the bridge account's rank has Modify Guild MOTD. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
Move the bot's role above @role.
The verified role was deleted. Pick a new one under Role sync.
A guild member role was deleted. Pick a new one under Role sync.
A join role was deleted. Pick a new one under Role sync.
The rank role of Officer was deleted. Pick a new one under Rank roles.
Nobody can move up to Elite because it is not below the bridge account's rank.
Guild chat is off
Steve joined the guild but is banned. Hybridge can't kick them until the bridge account's rank has the Kick Members permission. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
Steve is in the guild but is banned. Hybridge can't kick them until the bridge account's rank has the Kick Members permission. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
```

## Grey buttons on the member card

The member card shows each of its buttons, with its emoji at the start of its label. A button that can't work for this officer and this member is grey, and one small line under the buttons says why. The line gives each reason once, in this order: the officer's roles, the member's rank, and the bridge account's guild permissions. A button gives only its first reason. A line that names a guild permission adds who can grant it, as a page does, and has a "Check again" button at its right. These are the texts:

```text
You need an officer role for the grey buttons.
Your roles can't use the grey buttons.
Their rank is too high for the bridge account.
Mute and Unmute are off until the bridge account's rank has Mute Members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.
Promote, Demote, Set rank, Mute, Unmute, and Kick are off until the bridge account's rank has Change ranks, Mute Members, and Kick Members. The Guild Master can add them to that rank, or a member with Change ranks can move the bridge account to a rank that has them.
```

## Answers on the member card

The member card is a page of the panel, so the answer to its action is one line at the bottom of the card, not a private message. The line is the action's title in bold, a "·", and the answer, as the answer card shows them. A kick's question shows the same way, with a "Confirm" and a "Cancel" button under it. A new action, another member, or Back takes the line away. These are the texts:

```text
**Promote** · [VIP] Steve was promoted from Member to Officer
**Demote** · Another officer must approve this. The request is in #officers.
**Not allowed** · Only officers can use /kick.
**Kick** · Kick Steve? Reason: spam
**Kick** · That is not the player's name. Type **Steve** to kick them.
**Kick** · Cancelled.
**Kick** · Nobody confirmed it within a minute.
```

## Link members

The Link members page under Members has a plain title, as other pages do, and one line under it on what it does. Its list says how many guild members aren't linked and how many have a suggestion, then one row for each, 20 to a page. A row names the player, then the suggested member and the source, or how many candidates a conflict has. Under the list, the "Pick a member to review" menu starts the review at that member, and the "Review N members" and "Link N suggested" buttons sit on one row. The bottom row holds Back, Previous, and Next. A review card has the player's head beside the name, rank, and last seen, then the suggested member's avatar beside the name that the server shows, the username, and why. The Skip and Link buttons follow Back in the bottom row, and Link is grey while the card has no member to link. A pick in the member menu links that member at once and moves on, as Link does. These are the texts:

```text
## Link members
Link guild members to their Discord accounts. A suggestion comes from the Discord name on the player's Hypixel profile, or from a server member with the same name.
-# Reading the server members from Discord…
-# Reading the guild member list…
> ⚠️ **Suggestions are off** until the bot has the Server Members intent. Turn it on under Bot in the Discord Developer Portal.
Discord didn't send the server members. Open the page again.
Every guild member is linked.
**5 members aren't linked** · 4 suggestions
Lanternmoth → @lantern.moth · Hypixel profile
Quill → @quill_new · display name on Hypixel profile
Mossy → @harbor_light · name match
Fern_Glade · no suggestion
Bramble · 2 candidates
Wren → @wren.and.quill · Hypixel profile · also suggested for another member
-# Reading Hypixel profiles… 12 of 34
**1 member gets linked.** Their Hypixel profiles name these Discord accounts.
Lanternmoth → @lantern.moth
## Link members · 2 of 5
### Lanternmoth
Rank **Member** · seen 2 hours ago
Suggested: **lantern.moth** · @lantern.moth
-# Their Hypixel profile names this Discord account.
-# Their Hypixel profile names this display name, not the username. Check that it's them.
-# Same name as their Minecraft name. Check that it's them.
-# Also suggested for Wren.
2 candidates. Pick the right one in the menu.
No suggestion. Pick their Discord member, or skip.
@fernglade is linked to OldFern already. Pick someone else.
Mossy is linked to @harbor_light already.
@helperbot is a bot. Pick their own account.
Mossy isn't in the guild anymore, so they weren't linked.
The bridge can't check right now that Mossy is still in the guild. Try again in a moment.
The bridge can't check right now that these players are still in the guild. Try again in a moment.
-# 1 linked · 1 skipped
**Linked 21 members.** Skipped 4.
-# 9 members are still not linked. Review again to pick their Discord accounts.
-# Every guild member is linked now.
Only admins and roles with /forcelink can use this page.
```
