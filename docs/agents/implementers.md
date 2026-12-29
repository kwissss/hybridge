# Implementer and review subagents

How a run with one integration branch and an implementer subagent for each ticket works in this repo.

## For the implementer

The prompt names the ticket, your branch, and the integration branch. In the commands, `$base` is the integration branch.

1. Start from the integration branch. A new worktree starts from `main`, so run `git merge-base --is-ancestor $base HEAD || git reset --hard $base`, and then create your branch. Write files only in your worktree and in the scratchpad, because a path above the worktree is in the checkout of the maintainer. Before the first build, copy the build cache of that checkout into your worktree, so that Cargo compiles only this crate: `mkdir -p target && cp -a --reflink=always "$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/target/debug" target/`. It goes away with the worktree. If `cp` fails, run `rm -rf target` and build without the cache, because a full copy takes 30 GB.
2. Read `docs/standards/tests.md` and the file of `docs/standards/` for the area of the ticket, as `CODING_STANDARDS.md` lists them. The Standards reviewer checks `docs/standards/code.md` and `docs/standards/words.md`.
3. Build the ticket. Run each new test before the code that it covers, and save the failure for the PR's Evidence section with `cargo nextest run --cargo-quiet --locked <test>`, which leaves out the compiler's progress lines. Report each new test that has no failing run, with the reason.
4. If the ticket allows no edit of existing tests, run `mise run test-edits $base`. It prints each line of an existing test that you changed, also an import, and it must pass. A new test can name a helper by its path, such as `panel::panel_press`. If the helper is private, make it `pub(super)`, which the check allows, and do not copy it. If the ticket cannot be done without an edit, commit what you have, stop, and report the test and the reason.
5. Commit with `git commit -s` and a Conventional Commits message about the change. Only the PR's AI disclosure names an AI tool.
6. Merge the integration branch with `git merge --no-ff --signoff --no-edit $base && mise run ci:code`. A plain `git merge` fails where Git is set to `merge.ff = only`, and `&&` keeps CI from running on an unmerged branch.
7. If the change touches the build, as `AGENTS.md` lists it, run `mise run ci` instead of `mise run ci:code`. Run it in the foreground, with a timeout of 10 minutes, and wait for its end. A job that still runs in the background keeps the worktree locked.
8. Save the output behind each claim of your report, such as a failing test, a build log, or a log line of the bridge, to a file in the scratchpad, and give its path beside the claim. A reviewer cannot confirm a claim whose output is gone.
9. Report the branch, the commits, the result of the CI task that you ran, and each outcome that differs from the ticket or from the behavior before, also one that looks too small to matter. The PR body lists them.

The push, the PR, the issues, and the `live:*` tasks stay with the session that started you.

## For the session that started it

- Start the subagent from inside the repo, because the worktree is not created elsewhere.
- Merge in a worktree of the integration branch, so the checkout of the maintainer keeps its branch. `mise run agents:worktree <branch>` makes it with a warm build cache, and prints its path and the `CARGO_TARGET_DIR` that each cargo and mise command in it needs. Keep the worktree until the PR is merged. A second call prints the same paths.
- Merge a finished branch yourself with `git merge --no-ff --signoff <branch>`, and run the CI task that `AGENTS.md` names after it. Start a merger subagent only for a conflict.
- When you start a merger subagent or the Standards reviewer, pass `model: "sonnet"`. Implementers and the Spec reviewer keep the model of the session.
- When a subagent runs a code review, name the branch to review and say that the review covers its diff since `main`. A review of "main" reads the code that is already there. Give the spec reviewer the paths of the saved output from the reports.
- A reviewer that runs code, for example to put a bug back or to run a test at another commit, does it with `mise run agents:worktree <ref> <command>...`, which leaves the worktrees of others alone and removes its own at the end.
- A new subagent, not the session that wrote or ordered the change, reviews every change before its PR, and each round of fixes as a diff of its own from the last reviewed commit. A change of wording alone, such as a comment or a typo, needs no review, unless players or admins read the text. A fix is new code, and it can break what the first review found correct.
- Once the PR is merged, run `git fetch` and `mise run agents:clean <integration branch> <finished branch>...`. For branches that each had a PR of their own, the integration branch is `main`. The task removes the worktree and the build cache of each branch, and each finished branch. It keeps a branch that is not merged or has uncommitted files, and says why. It also takes the worktree of an integration branch that is only pushed, so do not run it earlier.

## For a reviewer

These rules are for a review of code. The review of an issue follows `.claude/agents/issue-reviewer.md`.

- Report a bug only if you can name the input or the order of events that triggers it and what a member, the staff, or the operator then sees, and only if that is serious: a crash, lost data, a leaked secret, or a wrong result. The rules of `CODING_STANDARDS.md` are a separate matter, and each breach of one counts.
- A line that loses or garbles a value is a wrong result for any name that Minecraft or the form allows.
- Before a review suggestion changes or removes a branch of the code, show the input that the branch guards, in a test or in a trace of the code. The suggestion can be wrong about a case that it does not mention.
