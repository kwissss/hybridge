# Implementer and review subagents

How a run with one integration branch and an implementer subagent for each ticket works in this repo.

## For the implementer

The prompt names the ticket, your branch, and the integration branch. In the commands, `$base` is the integration branch.

1. Start from the integration branch. A new worktree starts from `main`, so run `git merge-base --is-ancestor $base HEAD || git reset --hard $base`, and then create your branch. Write files only in your worktree and in the scratchpad, because a path above the worktree is in the checkout of the maintainer.
2. Build the ticket. Run each new test before the code that it covers, and save the failure for the PR's Evidence section with `cargo nextest run --cargo-quiet --locked <test>`, which leaves out the compiler's progress lines. Report each new test that has no failing run, with the reason.
3. If the ticket allows no edit of existing tests, run `mise run test-edits $base`. It prints each line of an existing test that you changed, also an import, and it must pass. A new test can name a helper by its path, such as `panel::panel_press`. If the helper is private, make it `pub(super)`, which the check allows, and do not copy it. If the ticket cannot be done without an edit, commit what you have, stop, and report the test and the reason.
4. Commit with `git commit -s` and a Conventional Commits message about the change. Only the PR's AI disclosure names an AI tool.
5. Merge the integration branch with `git merge --no-ff --signoff --no-edit $base && mise run ci:code`. A plain `git merge` fails where Git is set to `merge.ff = only`, and `&&` keeps CI from running on an unmerged branch.
6. `mise run ci:code` leaves out the image build, which the session runs on the integration branch. If you changed the `Dockerfile`, `.dockerignore`, `build.rs`, the toolchain, or the dependencies, run `mise run ci` instead. Run it in the foreground, with a timeout of 10 minutes, and wait for its end. A job that still runs in the background keeps the worktree locked.
7. Save the output behind each claim of your report, such as a failing test, a build log, or a log line of the bridge, to a file in the scratchpad, and give its path beside the claim. A reviewer cannot confirm a claim whose output is gone.
8. Report the branch, the commits, the result of the CI task that you ran, and each outcome that differs from the ticket or from the behavior before, also one that looks too small to matter. The PR body lists them.

The push, the PR, the issues, and the `live:*` tasks stay with the session that started you.

## For the session that started it

- Start the subagent from inside the repo, because the worktree is not created elsewhere.
- Merge in a worktree of the integration branch in the scratchpad, `git worktree add <scratchpad>/integration <branch>`, so the checkout of the maintainer keeps its branch.
- Merge a finished branch yourself with `git merge --no-ff --signoff <branch>`, and run `mise run ci` after it. Start a merger subagent only for a conflict.
- When you start a merger subagent or the Standards reviewer, pass `model: "sonnet"`. Implementers and the Spec reviewer keep the model of the session.
- When a subagent runs a code review, name the branch to review and say that the review covers its diff since `main`. A review of "main" reads the code that is already there. Give the spec reviewer the paths of the saved output from the reports.
- At the end, run `mise run agents:clean <integration branch> <finished branch>...`. It keeps a branch that is not merged or has uncommitted files, and says why. Then remove the worktree of the integration branch.
