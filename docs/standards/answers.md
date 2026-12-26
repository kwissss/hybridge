# In-game answer standards

Every answer to a command in the game uses one compact style. The helpers in `src/bridge/answer_style.rs` write the numbers, lists, and durations.

## How Pridge reads an answer

Pridge reformats only the lines of the bridge account. It tests each line against the rules in its `formats_default.json` (shrimple-guild/pridge, commit 480d447):

- A line that matches a rule shows as a colored block of several lines. Many rules use `|` between fields.
- The last rule, `^(.+): (.+)$`, shows a line as a relayed Discord message, with the text before the first `: ` as the sender. The pattern alone splits at the last `: `, but Pridge's code then puts the text back together, so a message can hold `: ` too.
- A line that matches no rule shows unchanged.

## Rules

1. An answer that Pridge has a rule for uses that rule's exact shape, `|` included. For example, `/level` answers `SkyBlock level for PolarBlunk (Apple): 539 | Total XP: 53,923 | XP for level 540: 77`. A test checks the answer against the pattern of the rule, copied from Pridge.
2. Any other answer has no `: `, so Pridge cannot take it for a Discord message. For example: `12 of 40 online. List sent to Discord.`
   An answer from Soopy is the exception: `Soopy: Refraction's networth: $198,384,237,223 (#50)`. Pridge then shows it as a message from Soopy, so everyone sees where the answer comes from. The text after `Soopy: ` is Soopy's own, so the other rules do not cover it, except that it is one line. While Soopy does not answer, the line is Hybridge's own and follows the rules.
3. One answer is one line. A sentence ends with a period. A line that ends with a version has none, so that the period does not read as a part of the version: `Hypixel connected, Discord connected, up 20s, version 0.1.4`.
4. A number over 999 has a comma as the thousands separator: `12,345`. A very large value can use `K`, `M`, or from a billion on `B`, with at most one decimal: `1.2M`.
5. A duration uses short units: `3d 4h`, `5m`, `12s`. It shows at most two parts, the largest part that is not zero and the part after it, and it leaves out a part that is zero. So 1 hour and 7 seconds is `1h`.
6. A count of a total is `12 of 40`, never `12/40`.
7. Apart from the Pridge shapes of rule 1, the parts of an answer are joined with commas or a new sentence. An answer has no `|`, no `·`, and no emojis. The only marker symbol is `➩`, which Pridge needs for split messages.
8. The same kind of answer uses the same wording. For example, the game's answer to /online with a rank is `2 with the rank Officer online.`, as the count on Discord is. When the list went to Discord, after a slash command, the prefix in a bridge channel, or the prefix in the game, `List sent to Discord.` follows. The list for the prefix in the game goes to the guild channel, and while the bridge cannot post there, the game gets only the count. An error says what to do next.

## Bold in a bridge channel

The game shows `**` as typed, so no line in the game has bold. In a bridge channel, the answer of `coleweight` shows the player's name and every number in bold, except the days of the gain: `**Alex** (Apple) has **1,491** coleweight (**#6,560**, top **4.93%**), **+12.5** in 7 days.` A sign, a `#`, or a `%` is part of its number. The words are the same as in the game. When a filtered word, a rewrite for Hypixel, or the length limit changes the line in the game, the bridge channel shows that line without bold. Every other answer shows without bold.
