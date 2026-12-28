## Agent skills

### Issue tracker

Issues live in GitHub Issues for kwissss/hybridge, managed with the `gh` CLI. Before you write an issue or a PR body, read `docs/agents/issue-tracker.md`.

### Triage labels

The five default triage labels are used unchanged: `needs-triage`, `needs-info`, `ready-for-agent`, `ready-for-human`, `wontfix`. See `docs/agents/triage-labels.md`.

### Domain docs

Single-context: one `GLOSSARY.md` and `docs/adr/` at the repo root. See `docs/agents/domain.md`.

### Implementer and review subagents

Before you start a subagent that reviews or changes the code, try a change in a throwaway worktree, or merge an implementer's branch, read `docs/agents/implementers.md`. Name that file in an implementer's prompt. Before you open a PR, also for a change that you made yourself, have it reviewed as that file describes.

## Coding standards

Before you write or review code, read `CODING_STANDARDS.md` and the files that it names for your change. Read each file with a command of its own, because the output of a command that prints several of them is cut off. When the maintainer corrects a repeated mistake, add its rule there. Before a push, run `mise run ci:code`. If the change touches the `Dockerfile`, `.dockerignore`, `build.rs`, the toolchain, or the dependencies, run `mise run ci` instead, which also builds and starts the image. CI builds the image for every PR.

## Live tests

Live checks against real Hypixel and Discord run through the `live:*` mise tasks, with the accounts in `.env`. `mise run live:discord <guild|officer|log>` shows what the bot posted, so check cards, chat lines, notices, and alerts there before you ask the maintainer. To type as a member yourself, start the bridge with `mise run live:start --test-webhook`, and then post with `mise run live:say '!coinflip' 'hello'`, which waits 3 seconds after each message. The messages come from a webhook named "hybridge tester", a member without roles. To link it to a Minecraft account, for example for `!dice stats`, add `--test-player <name>` to the start. The bridge account works, because it is in the guild. Slash commands, `/config`, and commands typed in the game still need the maintainer. To see what Hypixel answers to a line, send it as the bridge account with `mise run live:game 'g online'`, after the same start. To see what the Hypixel API answers about a player, run `mise run api:hypixel player <name> '<jq filter>'`, which needs no bridge. `mise run live:log` shows the chat lines, sends, and alerts of the running bridge. Stop the bridge with `mise run live:stop`, which sends SIGTERM and saves the log. For a check of traces, start it with `--trace`, stop it, and then read them with `mise run live:traces`.

For another volume or the bot without the Server Members intent, use `live:start --volume <name>` and `--without-members-intent`. `live:volume <new volume> <image>` makes a volume from any release and copies the login. Give it `--other-bot` first when the new volume is for the other bot.
