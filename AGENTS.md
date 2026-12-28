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

`CODING_STANDARDS.md` lists the standards. Before you write code, read `docs/standards/tests.md` and the file of its area, such as `docs/standards/requests.md` for a request or a queue. A reviewer reads all that the list names for the change. Read each file with a command of its own, because the output of a command that prints several of them is cut off. When the maintainer corrects a repeated mistake, add its rule there. Before a push, run `mise run ci:code`. If the change touches the `Dockerfile`, `.dockerignore`, `build.rs`, the toolchain, or the dependencies, run `mise run ci` instead, which also builds and starts the image. CI builds the image for every PR.

## Live tests

Before you run a `live:*` task, check something against real Hypixel or Discord, look for what the Hypixel API answers, or ask the maintainer to check something live, read `docs/agents/live-tests.md`.
