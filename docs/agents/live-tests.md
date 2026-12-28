# Live tests

Live checks against real Hypixel and Discord run through the `live:*` mise tasks, with the accounts in `.env`. Slash commands, `/config`, and commands typed in the game need the maintainer. Before you ask, check what the tasks below can show, such as cards, chat lines, notices, and alerts.

## Start and stop

- `mise run live:start` builds the image and starts the bridge. Add `--test-webhook` to type as a member or to send lines into the game.
- `mise run live:stop` sends SIGTERM and saves the log.
- `mise run live:reconnect` closes the connection to Hypixel from outside, waits until the bridge has logged in again, and shows the log of that time. Discord stays connected.
- For another volume, add `--volume <name>`. For the bot without the Server Members intent, add `--without-members-intent`.
- `mise run live:volume <new volume> <image>` makes a volume from any release and copies the login. Give it `--other-bot` first when the new volume is for the other bot.

## Look and send

- `mise run live:discord <guild|officer|log>` shows what the bot posted: cards, chat lines, notices, and alerts.
- `mise run live:log` shows the chat lines, sends, and alerts of the running bridge.
- `mise run live:say '!coinflip' 'hello'` posts as a member, and waits 3 seconds after each message. The messages come from a webhook named "hybridge tester", a member without roles. To link it to a Minecraft account, for example for `!dice stats`, add `--test-player <name>` to the start. The bridge account works, because it is in the guild.
- `mise run live:game 'g online'` sends a line as the bridge account and shows what Hypixel answers.
- Give each line of a test a text that no earlier line had. Hypixel refuses a repeated line, and the refusal says nothing about whether a new line would arrive. Only the echo of a line in the log shows that it arrived.
- For a check of traces, start the bridge with `--trace`, stop it, and then run `mise run live:traces`.

`mise run api:hypixel player <name> '<jq filter>'` shows what the Hypixel API answers about a player. It needs no bridge.
