# Discord message standards

These rules cover the look of every message on Discord outside `/config`: guild notifications, notices, news, cards, private answers, direct messages, and the log channel. `docs/standards/words.md` covers the wording. Three things have a look of their own:

- An answer post, which is what a bridge channel shows for the answer to a `!` command, follows `docs/standards/answers.md` instead of this file.
- Relayed chat has the look that an admin picks.
- The Bridge status card in the log channel follows `docs/standards/words.md`.

An older message can still have another look, and so can an example of it in `docs/standards/words.md`. When a change touches the text of such a message, the message gets the look of these rules, and the change updates the example.

## Text

1. The first line says what happened, and who did it when somebody did: `Hybridge muted Steve for 1 hour.`
2. Bold marks the one thing that a reader looks for and that differs each time, such as a name or a result. Two bold parts never stand directly next to each other, because they read as one. A plain word or a comma stands between them.
3. A text is in full sentences. Only a header, a label, a value, a line of a list, and small text can be shorter.
4. When somebody waits for a date, its countdown follows it: `<t:1700000000:f>, <t:1700000000:R>`. A short sentence or small text can have only the countdown.
5. Small text (`-#`) is for a detail that most readers can skip. A login notice, a name change, a notice that the bridge is online, offline, or reconnecting, and the reply to a message that did not reach the game are small as a whole, because they stand in a busy chat channel.

## Players

1. The head of a player stands before the name. At the start of a line, a wide space (U+2002) follows the head. Inside a line, a normal space stands on both sides. A guild notification or a post of the officer channel that names two players shows both heads. In the notification, only the player whom it is about is bold. In the officer channel, both names are. A board such as `/top` has the place such as `#4`, the head, and the name, with narrow spaces after the place so that the heads stand in one line. The lists of `/online` and `/list` have no heads. When the large head stands beside the text, a heading has no small head, and neither does a first line that starts with the name.
2. The Hypixel rank stands before the name, and is bold with it, when the message from Hypixel that the text is about has it. Otherwise the text has only the name, and the bridge does not look the rank up. The same two lists leave it out, and a card where somebody decides has it only in the heading and the small line.

## Parts of a card

1. A fact is a label in bold, a dot, and the value, with one fact on each line: `**Reason** · Spamming`. In small text, a dot stands between two facts: `-# Requested by <@7> · Expires <t:1700000000:R>`.
2. The color says what the event means for the player or the bridge, and not only whether a command worked. So the answer to `/mute` is red, and the one to `/promote` is green. Green is for somebody who gets something, and for a problem that is over. Red is for somebody who loses something, and for a failure. Yellow is for a question, a wait, or a change that is neither.
3. A button names what it does, such as `Kick`, and never `Confirm`. A button that says yes to a request is green, and one that refuses or takes something away is red, such as `Deny`, `Leave`, or `Unlink`. Any other button is grey. A link is a link button.
4. A command that a reader has to copy has its values filled in and stands in a code block of its own. A command that a sentence only names stands in code marks.
5. A card with a heading has a divider right above its buttons, and so does a log entry. When small text below a divider is the last thing before the buttons, that divider is enough. A card without a heading has none there.

## Kinds of messages

Each kind has one look, so a reader knows it at a glance. Where a rule of a kind differs from the rules above, the rule of the kind applies. A private answer or a direct message that asks a question keeps the look of its own kind.

### A card where somebody decides

Join requests, approvals, and invitations are such cards. The heading (`###`) says what it is about, and the large head of the player, or of whoever sent the invitation, stands beside it. The facts for the decision follow, and then a small line, such as who asked and when it expires, or the linked account of a player who wants to join. What needs more attention, such as earlier kicks, follows below a divider.

When it ends, the card stays. Its heading says how it ended, its color changes, and the buttons that no longer work go away. When an officer denied or approved it, the small line says who did it and when, in place of the expiry. After an invitation expired, it says when. Otherwise the small line stays.

### A private answer

An answer about one player or one action has no title. `/help`, `/status`, and `/quest` have a heading, and `/online` and `/list` have their count as the title. A board such as `/top` has a heading, a divider, and its rows. When it has small text, another divider and that text follow. An answer of one sentence has no bold, apart from the name of a player. When text follows that the reader needs, the first line is bold, and details stand in small text below a divider. The answer to a moderation command or a ban, such as `/mute` or `/ban`, an answer with the values of a player such as `/nextrank`, the answer after a sign-up, and the answer of a game or of a chips command have only their names and results in bold, also when text follows. In the answers of the games and the chips, only the player whom the answer is about has a head, and the new balance stands in small text without a divider. The answer that confirms a change to an inactivity notice has the bold first line and the large head of the player, also when an officer set or ended it for them.

The success icon confirms a change, the error icon is for a refusal, and an hourglass is for a wait.

### A direct message

A member can get it at any time, so it says where it comes from and why. The heading names the guild and has no head, and the large picture is the icon of the Discord server. The text says what happened, and what the member can do. After a divider, a small line names the linked account, or gives the time of the request that the message answers. The offer of a slot and the notice after an automatic link have no such line, because their text names the player. Neither does the message about a request that a restart ended, because the bridge does not know its time.

The buttons do what the message asks for, right in the direct message. The last one is a link, `Open the Discord server`. After a press on `Keep link` or `Unlink`, one sentence without a heading says what happened, and only that link is left.

### A log entry

Staff skim the log channel, so every entry and alert has the same three parts, with a divider between them:

1. The header: the head of the player or an icon, and what happened in bold, in a few words, mostly two to four, such as `Member muted`. It makes sense without the facts. An entry about a player has the head, and an entry about a failure has the error icon, so the two kinds of red stand apart. Any other entry has an icon that fits it.
2. The facts, at least one. The same fact has the same label in every entry, and the facts keep one order: what the entry is about (such as `Player`, `Command`, or `Setting`), `Member`, `Before`, `After`, `By`, `Approved by`, `Until`, `Reason`, and `What to do` last. Hypixel's own line is left out when the facts say the same. When the bridge acted on its own, `By` names the feature, such as `Auto-accept`.
3. The small line: the UUID of the player when there is one, and the time.

An alert that somebody has to act on has the fact `What to do`, with one step in each sentence. The entry about the end of a problem uses the words of the problem: `Database backup failed`, and then `Database backups work again`.
