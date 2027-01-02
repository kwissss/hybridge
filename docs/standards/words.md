# Words that players and admins see

These rules cover every text that someone reads on Discord or in the game: panel pages, cards, command answers, in-game lines, alerts, and errors. `docs/standards/answers.md` adds the format of in-game answers. The texts themselves are in the source and its tests, so this file quotes a text only as an example.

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
6. An error says what went wrong and what to do next, in one or two short sentences. The next step works in each case that shows the text, also in a log line. A log line can leave the step out. So can an answer about a player who may be somebody else, when only that player can do the step.
7. The same thing has the same name everywhere, and the name comes from `GLOSSARY.md`.
8. Each setting and each action of a page is a section: its name, one line that says what it does, and its value or action on the button at the right. A click on the button changes the setting or runs the action. A page with many settings of one kind, such as the daily limits, can keep one shared row of buttons such as "Kicks: 10 a day", with one line above the row that explains the group. A menu cannot sit in a section, so a setting with a menu shows its name and line above the menu.
9. A setting that belongs to a switch shows right under the switch's row. Discord cannot indent a row, so its title starts with "↳ ", and its line starts with "For" and the switch's name, also when a variable sets it. The settings of the chat look belong to its menu in the same way, but the chat look has a page of its own, so their lines leave its name out and start with a capital letter.
10. Hypixel's text on Discord, such as a command answer, an alert that quotes Hypixel, a notice, or an unhandled line, leaves out the empty lines and the dashed divider lines that space it in the game. The bridge drops them where game text comes in, so no text on Discord needs to leave them out on its own. Only the answer of `/raw` shows them, because an admin copies it as a test fixture. A title, such as "Guild Log (Page 1 of 1)", stays.

## The README and the user docs

The README is a front page. It holds what Hybridge does, a quick start, and links, and it stays under 5 KB. Reference text goes to the page of its topic:

- `docs/setup.md`: the bridge account, the Discord bot, and the Hypixel keys
- `docs/commands.md`: the commands and who can use them
- `docs/configuration.md`: the settings, their variables, and the bridge's server
- `docs/operations.md`: upgrades, backups, connections, logs, health, metrics, and telemetry

Rules for these pages:

- A page says what an admin must do or decide. What Hybridge shows by itself, such as the metrics with their descriptions at `/metrics`, gets one sentence that says where to look.
- A paragraph has at most four sentences. Steps in order are a numbered list.
- A new feature gets at most one line in the README. Internals, such as span names and retry rules, stay in the code and `docs/adr/`.

## Examples

| Before                                                                                                                   | After                                                                                                                                                                           |
| ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Members with these roles use officer or admin commands.                                                                  | Who can use officer and admin commands.                                                                                                                                         |
| Officer roles · officer chat and moderation                                                                              | **Officer roles** · Can moderate and see officer chat.                                                                                                                          |
| Each officer can kick, mute, and ban this often in 24 hours. Admins have no limit.                                       | How many times one officer can do each per day.                                                                                                                                 |
| Kicks · 10 a day · with /kick, then a "Change kicks" button                                                              | A "Kicks: 10 a day" button                                                                                                                                                      |
| A "Hypixel status: on" button                                                                                            | **Hypixel status** · Posts Hypixel outages, fixes, and maintenance. · with an "On" button at the right                                                                          |
| A "Schedule MOTD" button                                                                                                 | **Schedule MOTD** · Shows a MOTD for a set time, then puts the old one back. · with a "Schedule" button at the right                                                            |
| **Minimum level** · Auto-accept takes only players at this SkyBlock level or higher.                                     | **↳ Minimum level** · For auto-accept and the waitlist: only players at this SkyBlock level or higher.                                                                          |
| A plain "Waitlist is off until the bot can view and post in #channel." under the waitlist's menu                         | > ⚠️ **Waitlist is off** until the bot can view and post in #channel.                                                                                                           |
| **Guild channel**, then its menu                                                                                         | **Guild channel** · Guild chat shows here, and messages here go to the game. · then its menu                                                                                    |
| An officer's action waits in the officer channel until another officer or an admin approves it. Admins need no approval. | Needs a second officer's OK                                                                                                                                                     |
| Member · no conditions, so its members only move up                                                                      | Member · Start, with "needs a condition" on each rank above it that has none                                                                                                    |
| 🟢 Hypixel: Steve, as a status line of the panel                                                                         | 🟢 Connected to Hypixel as Steve. The "Back online" alert in the log channel is the exception: it shows one 🟢 line for each side, such as "🟢 Discord" and "🟢 Hypixel: Steve" |
| 🔴 Not relaying: no guild channel is set                                                                                 | 🔴 Guild chat is off: no guild channel is set                                                                                                                                   |
| Hypixel did not list the MOTD: You do not have a MOTD! Use /guild motd add to add one!                                   | The guild has no MOTD yet. Under it, a "Set MOTD" section with a "Set" button, which become "Edit MOTD" and "Edit" once the MOTD has lines                                      |
| ⚫ **Bob** · not seen yet                                                                                                | ⚫ Bob, with no last seen text until the bridge sees Bob online. Sorted by last seen, the list keeps "not seen yet", because it says why Bob is at that place                   |
| 🟢 **Steve** · online now                                                                                                | 🟢 Steve, with only the rank headings of the member list in bold                                                                                                                |
| **Steve**, an online member in /list                                                                                     | 🟢 Steve, with a plain name as in the member list                                                                                                                               |
| **Alex** · Member · seen 2 months ago, in the purge list                                                                 | Alex · Member · seen 2 months ago, with plain names as in the member list                                                                                                       |
| **Alex** · Member → Officer, in the Automatic ranks preview                                                              | Alex · Member → Officer, with plain names as in the member list and the purge list                                                                                              |
| #21 Alex · 180, in the standings of a competition                                                                        | #21 **Alex** · 180, with the head of each player before the name, and each name in bold, unlike in the member list, so it stands out between the head and the gain              |
| A "Pick a member" menu, and only a "Next" button on the first page                                                       | A "Pick a member on this page" menu, and "Previous" and "Next" on one row on every page, with "Previous" disabled on the first page and "Next" disabled on the last             |

## Chat look

The Chat look page under Chat starts with the "Chat look" menu. Under it, each setting of the look shows with "↳ " while it applies to the picked look, and hides otherwise.

The Chat topic shows the page's section as "Look card · Hypixel rank off · Guild rank on". A member whose rank has no tag shows no guild rank.

## Login notices

The Guild notifications page under Chat has the "Logins" menu, which picks how logins and logouts show.

A login notice is small text with only the name in bold. A grouped one starts with the time, and a player without a head keeps a gap of the same width in its place. A single one has a green or red bar and no time, because Discord shows the time of the post.

## Find a member

The Members page has a "Find a member" button under its "Pick a member on this page" menu and its Previous and Next buttons. The button opens a "Find a member" form with one field, "Name or part of a name". The bridge looks for that part in each member's Minecraft name, in any case. One match opens that member's card. Otherwise a line under the button says what matched, and a "Pick a member who matches" menu holds the first 25 matches.

## The overview's title

While the bridge account is in a guild whose name the member list gave, the overview's title is the guild's name. One small line under it says what the panel is, then the guild's level, how big the guild is, with Hypixel's limit of 125 members, how many are online, and since when the guild exists, each after a "·". The level and the date come from the guild info, so until it comes, the line leaves them out. The date is a Discord timestamp, so each reader sees it in their own format. A later fact about the guild joins that line after another "·". The Discord server's icon shows beside the title. Outside a guild, or before the member list names the guild, the title is "Hybridge settings" with no line under it. The status card in the log channel keeps its own title.

## Problems on the panel

How a problem reads:

- A problem is a sentence that starts with ⚠️ and puts its first words in bold. Where a fix exists, the sentence says what to do.
- A disabled feature's sentence says what is off first, then what it needs, such as "Role sync is off until the bot has Manage Roles."
- Only problems are quotes: a setting's description never is.
- The overview's accent is yellow while it lists a problem, or while guild chat is off. The accent of any other page is yellow while the page shows a problem, from a disabled feature or from its own content, and blue otherwise. The Automatic ranks page follows the ladder that it shows, so an unsaved change counts.

On a page:

- A page shows a problem as a block quote, such as "> ⚠️ **Role sync is off** until the bot has Manage Roles."
- The page of a disabled feature shows its sentence once, with what is off in bold.
- A feature of one setting, such as nickname sync, shows it under that setting, and puts ⚠️ before the setting's title.
- A feature of the whole page, such as role sync on the Role sync page, shows it right under the page's title and description. So does a feature whose setting the reader does not see, such as the waitlist for an officer.
- For a permission in the game, the page adds who can grant it: "The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it."
- A feature that lacks a guild permission has a "Check again" button beside its sentence.
- While MOTD changes are off, the MOTD page also greys out its Set or Edit button and its Schedule button.

On the overview:

- Under its title, the overview shows one status line for the connection to Hypixel and one for guild chat. A status line fits on one line of a phone screen. Until the required setup steps are done, the setup checklist shows in their place.
- While the connection or guild chat works, its status line is small grey text that starts with 🟢, such as "🟢 Connected to Hypixel as Steve" or "🟢 Guild chat goes to #channel".
- Otherwise the line is normal text that starts with 🔴 and gives the reason, such as "🔴 Not connected to Hypixel" or "🔴 Guild chat is off: " and the reason. While guild chat still reaches Discord, the line says "one-way" and not "off".
- After Hybridge stopped reconnecting, the line for the connection is the text of the alert, which says what to do, and it may take more than one line. It also shows above the setup checklist.
- While there is a problem, the next block lists each problem on its own line under a "**⚠️ NEEDS ATTENTION**" heading. A small divider sets each block apart.
- The overview and the status card list each problem after ↳ under the heading, such as "↳ ⚠️ **Role sync is off** until the bot has Manage Roles." They leave out who can grant a permission. They also leave out MOTD changes while no MOTD is scheduled, because then nothing waits for them.
- The "Bridge status" card in the log channel shows the same status lines, and the same heading over the same sentences.

## Grey buttons on the member card

The member card shows each of its buttons, with its emoji at the start of its label. A button that can't work for this officer and this member is grey, and one small line under the buttons says why. The line gives each reason once, in this order: the officer's roles, that the member is the bridge account, the member's rank, and the bridge account's guild permissions. A button gives only its first reason. A line that names a guild permission adds who can grant it, as a page does, and has a "Check again" button at its right.

## Answers on the member card

The member card is a page of the panel, so the answer to its action is one line at the bottom of the card, not a private message. The line is the action's title in bold, a "·", and the answer, as the answer card shows them. A refusal without a title starts with its icon, and a lost connection has a second line in small text. A kick's question shows the same way, with a "Confirm" and a "Cancel" button under it. A new action, another member, or Back takes the line away.

## Link members

The Link members page under Members has a plain title, as other pages do, and one line under it on what it does. Its list says how many guild members aren't linked and how many have a suggestion, then one row for each, 20 to a page. A row names the player, then the suggested member and the source, or how many candidates a conflict has. A nickname that only contains the player's name, such as "Sir Mossy (EU)" for Mossy, is a name match when nothing stronger matches and exactly one server member without a link has such a nickname. Otherwise it is left out, so a short name does not list strangers. Under the list, the "Pick a member to review" menu starts the review at that member and reads their Hypixel profile, and the "Review N members" and "Link N suggested" buttons sit on one row. The bottom row holds Back, Previous, and Next. A review card has the player's head beside the name, rank, and last seen, then the suggested member's avatar beside the name that the server shows, the username, and why. While the read of a picked player runs, the card says so, and after a failure it says that the Hypixel API didn't answer. The Skip and Link buttons follow Back in the bottom row, and Link is grey while the card has no member to link. A pick in the member menu links that member at once and moves on, as Link does.

On a server with more than 10,000 members, the page doesn't read the member list. It searches Discord for each player's Minecraft name, and for the Discord name on their Hypixel profile once the page has read it. The suggestions show as the answers come in, over the line "Looking for their Discord accounts… 3 of 20", which counts the searches. "Link N suggested" counts a player only once every search for them has an answer. Discord finds only usernames and nicknames that start with the name, so the page doesn't suggest a member for a display name alone, "Sir_Mossy" for "sirmossy", or "[MVP] Mossy" for Mossy. A nickname such as "Mossy (EU)" is a name match when it is the only one among the members that the searches found.
