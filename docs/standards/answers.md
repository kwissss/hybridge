# In-game answer standards

Every answer to a command in the game uses one compact style. The helpers in `src/bridge/answer_style.rs` write the numbers, lists, and durations.

## How Pridge reads an answer

Pridge reformats only the lines of the bridge account. It tests each line against the rules in its `formats_default.json` (shrimple-guild/pridge, commit 480d447):

- A line that matches a rule shows as a colored block of several lines. Many rules use `|` between fields.
- The last rule, `^(.+): (.+)$`, shows a line as a relayed Discord message, with the text before the first `: ` as the sender. The pattern alone splits at the last `: `, but Pridge's code then puts the text back together, so a message can hold `: ` too.
- A line that matches no rule shows unchanged.

## Rules

1. An answer that Pridge has a rule for uses that rule's exact shape, `|` included. For example, `!level` answers `SkyBlock level for PolarBlunk (Apple): 539 | Total XP: 53,923 | XP for level 540: 77`. A test checks the answer against the pattern of the rule, copied from Pridge. One exception is `!collection` at the last tier: the shape needs the tier, which says nothing more there, so the answer is `PolarBlunk (Apple) has 6,075,164 Mithril.` The other one is the age of old data in rule 10.
   - A gain of rule 11 follows its number, inside the part that Pridge takes the number from: `Total XP: 53,923 (+204)`.
   - Pridge takes only a plain number for the total of `!trophyfish` and for the kills of `!be` with a family without deaths, and a gain makes it split the line of `!collection` with a next tier at the wrong place. So only a bridge channel shows these gains.
2. Any other answer has no `: `, so Pridge cannot take it for a Discord message. For example: `12 of 40 online. List sent to Discord.` The age of old data is an exception here too.
3. One answer is one line. A sentence ends with a period, and a line that is not a sentence has none. A line that ends with a version has none, so that the period does not read as a part of the version: `Hypixel connected, Discord connected, up 20s, version 0.1.4`.
4. A number over 999 has a comma as the thousands separator: `12,345`. A very large value can use `K`, `M`, or from a billion on `B`, with at most one decimal: `1.2M`.
5. A duration uses short units: `3d 4h`, `5m`, `12s`. It shows at most two parts, the largest part that is not zero and the part after it, and it leaves out a part that is zero. So 1 hour and 7 seconds is `1h`. One exception is the age of an old "online" answer of `!seen`, which is written out: `Steve was online 12 minutes ago`. The other one is the age of old data in rule 10.
6. A count of a total is `12 of 40`, never `12/40`.
7. Apart from the Pridge shapes of rule 1, the parts of an answer are joined with commas or a new sentence. An answer has no `|`, no `·`, and no emojis. The only marker symbol is `➩`, which Pridge needs for split messages.
8. The same kind of answer uses the same wording. For example, the game's answer to /online with a rank is `2 with the rank Officer online.`, and the card on Discord starts with the same count. When the list went to Discord, after a slash command, the prefix in a bridge channel, or the prefix in the game, `List sent to Discord.` follows. The list for the prefix in the game goes to the guild channel, and while the bridge cannot post there, the game gets only the count. An error says what to do next.
9. An answer has no filler words. It starts with its subject, and then gives the values: `Alex (Apple) skill average 48.2, Farming 50, Mining 60`, and not "Skill average for Alex (Apple) is 48.2, with". A board starts with what it ranks, with its days as `(7d)`, and then gives each player's place, name, and value: `Top Coleweight (7d), #1 Alex +37.84, #2 Steve +15.91 (3d)`. A line can stay a short sentence where that reads better, such as `Steve flipped heads.`
10. After a failed read of the Hypixel API, a stat command shows the last good data about the player, and the line ends with its age: `Steve (Apple) killed 412 Stoneworms and 98 Scathas (19%). (5h old)`. The age is in whole hours, rounded down, from `1h` to `23h`.
    - A line in a shape of rule 1 ends with it too, although Pridge then takes the age as a part of a value. `!trophyfish` matches no shape then, so its line shows as a Discord message.
    - `CommandAnswer::read_at` adds the age, and no command does it itself. A command that fills the line up asks `MemberProfile::line_fits`, which leaves room for it.
11. Some counts of a stat command show their gain of up to 7 days in parentheses after the number: `killed 412 (+1) Stoneworms`. A shortened number has a gain that is shortened on its own: `1.2M (+350)`. `Lookup::with_gains` finds the gains of a member profile, and `Core::with_earlier` those of other data. The coins of `!purse` and `!networth` can also fall, so they show a change up or down: `purse 3.9B (-120M)`. When the line is too long with its gains, the game shows none of them, because one number without its gain would look unchanged.

## The text in a bridge channel

A bridge channel shows the line of the game, with its result in bold. An answer can have a text of its own there, beside the line. It is the same answer, so it adds only these:

- A live time in place of a duration or a date: `ends <t:1700352000:R>` for `ends in 1d 23h`. It can be a countdown, a clock time, or both, as `!seen` and `!events` show them. A live time is not bold, because Discord marks it already.
- Line breaks, such as one line for each entry. A line break can take the place of a comma or a period, so the mayor and the minister show on a line each, and a line that is not a sentence has no period.
- The gains of rule 11 that the game has no room for.
- The head of a mayor before the name, in `!mayor` and `!nextmayor`.
- One line of detail in small text (`-#`), at the end. The time of data from Hypixel about a player joins it once the data is 5 minutes old: `-# Tier 10 of 15, 30 kills to tier 11. Updated <t:1700000003:R>.` The text does not have the age of rule 10, because this time says the same.
  The new balance after a bet, `daily`, or a payment stands there too, in place of the end of the sentence: `-# Steve now has 600 chips.` for `, and now has 600.`

The line in the game always holds the main result, so nobody in the game misses it.

When a filtered word, a rewrite for Hypixel, or the length limit changes the line, the bridge channel shows the changed line and not the text. When the text itself holds a filtered word, the bridge channel shows the line.

## Bold in a bridge channel

Bold helps a member find the result of an answer at a glance. The game shows `**` as typed, so no line in the game has bold. A line makes sense without the bold. The rules also cover the text of an answer that has its own.

1. Bold marks the subject, which is a player, an item, or a competition, and the result that the member asked for. A place, a gain, and a prize or loss are results too: `**Alex** (Apple) has **1,491** Coleweight (**#6,560**, top **4.93%**), **+12.5** in 7 days.` A result can be a word: `**Alex** flipped **heads**.`
2. A headline is a level, an average, or a total that a breakdown follows. The headline is bold, and its breakdown is plain: `**Alex** (Apple) skill average **48.2**, Farming 50, Mining 60`. In a list without a headline, the main value of each entry is bold: `**Alex** (Apple) slayers, Zombie **9** (1.2M XP), Spider **7** (150K XP)`. The sparkling critters of `!safari` are rare, so their count is bold after the breakdown: `Haunted 0, **7** sparkling`.
3. On a board, only the names of the players are bold: `Winter Rush, #1 **Bob** +5.5, #2 **Alex** +2, ends <t:1700352000:R>`.
4. Context stays plain: the profile, a label, a noun such as coins, the days of a gain, a filter such as a rank or a floor, a target, and the whole that a count is of, as in `**12** of 40 online.` A value that is unknown or missing is plain too. So is a gain or a loss in parentheses after a number: `killed **412** (+1) Stoneworms`. The gain of `!coleweight` is a result of its own and stays bold.
5. The whole value is bold, with its sign, `#`, `%`, `K`, `M`, or `B`, and with "up" or "down": `**-40** health`, `**5m 12s**`, `**down 1.2M** coins`.
6. A line without a result has no bold: an error, a hint, a confirmation, or an answer that there is nothing. Nor do the answers of `status` and `help`, or a result that is a whole phrase, as in `8ball`.

When a filtered word, a rewrite for Hypixel, or the length limit changes the finished line of an answer, the bridge channel shows that line without bold. An option of `pick` and a Discord name lose their filtered words before that, so their line keeps its bold.
