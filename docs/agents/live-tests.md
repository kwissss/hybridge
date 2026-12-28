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

## The Hypixel API

[Hypixel's API policy](https://developer.hypixel.net/policies/) does not allow a coding agent to make API requests or to read real answers, also when a person confirms it.

- Do not run `mise run api:hypixel`, and do not call `api.hypixel.net` in another way. The task is for the maintainer, in a terminal of their own, because the output of a command that starts with `!` reaches the agent.
- Ask the maintainer a question that yes or no answers, such as "Does a player without a pet have the field `pets_data`?". Do not ask for the answer of the API itself.
- In a live test, do not send a command that looks up a player or an item, such as `!skills`, and do not read its answer. The maintainer checks those.
- Do not open the recorded answers in `src/bridge/tests/fixtures/`. A new fixture is written by hand from the documentation, with a made-up player.
