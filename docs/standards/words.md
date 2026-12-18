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
6. An error says what went wrong and what to do next, in one or two short sentences.
7. The same thing has the same name everywhere, and the name comes from `GLOSSARY.md`.
8. A setting whose value fits on a button shows its name and value on the button, such as "Kicks: 10 a day". A click changes it. Such buttons share a row, with no label line above each.

## Examples

| Before | After |
| --- | --- |
| Members with these roles use officer or admin commands. | Who can use officer and admin commands. |
| Officer roles · officer chat and moderation | Officer roles: can moderate and see officer chat. |
| Each officer can kick, mute, and ban this often in 24 hours. Admins have no limit. | How many times one officer can do each per day. |
| Kicks · 10 a day · with /kick, then a "Change kicks" button | A "Kicks: 10 a day" button |
| An officer's action waits in the officer channel until another officer or an admin approves it. Admins need no approval. | Needs a second officer's OK |
| Member · no conditions, so its members only move up | Member · Start, with "needs a condition" on each rank above it that has none |
| Hypixel did not list the MOTD: You do not have a MOTD! Use /guild motd add to add one! | The guild has no MOTD yet. With a "Set MOTD" button, which reads "Edit MOTD" once the MOTD has lines |

## Disabled features

A feature that lacks a permission says so in one line, on its page and on the overview: the feature's name, then what to grant. A page with a feature that Hypixel refused has a "Check again" button under the lines. These are the texts:

```text
⏸️ **Guild chat** · Disabled until the bot can view and post in #channel
⏸️ **Officer chat** · Disabled until the bot can view and post in #channel
⏸️ **Guild notifications** · Disabled until the bot can view and post in #channel
⏸️ **Log channel** · Disabled until the bot can view and post in #channel
⏸️ **Waitlist** · Disabled until the bot can view and post in #channel
⏸️ **Role sync** · Disabled until the bot has **Manage Roles**
⏸️ **Nickname sync** · Disabled until the bot has **Manage Nicknames**
⏸️ **Chat style** · Disabled until the bot has **Manage Webhooks** in #channel
⏸️ **Auto-accept** · Disabled until the bridge account has **Invite members** in `/g permissions`
⏸️ **Waitlist** · Disabled until the bridge account has **Invite members** in `/g permissions`
⏸️ **Automatic ranks** · Disabled until the bridge account has **Change ranks** in `/g permissions`
⏸️ **Kicking banned players** · Disabled until the bridge account has **Kick Members** in `/g permissions`
⏸️ Not relaying: the bot can't view and post in the guild chat channel
Steve joined the guild but is banned. Hybridge can't kick them until the bridge account has Kick Members in /g permissions.
```
