# Issue tracker: GitHub

Issues and specs for this repo live as GitHub issues. Use the `gh` CLI for all operations.

## Conventions

- **Create an issue**: `gh issue create --title "..." --body "..."`. Use a heredoc for multi-line bodies.
- **Read an issue**: `gh issue view <number> --json number,title,body,labels,comments`.
- **List issues**: `gh issue list --state open --json number,title,body,labels,comments --jq '[.[] | {number, title, body, labels: [.labels[].name], comments: [.comments[].body]}]'` with appropriate `--label` and `--state` filters.
- **Make an issue a sub-issue of a parent**: `gh issue create --parent <parent> ...`, or `gh issue edit <parent> --add-sub-issue <child>` afterwards (`gh` 2.94+). Older `gh`: `gh api --method POST repos/<owner>/<repo>/issues/<parent>/sub_issues -F sub_issue_id=<child-db-id>` (database id, as in **Blocking** below). Without sub-issues, put `Part of #<parent>` at the top of the child body.
- **Blocking**: use GitHub's **native issue dependencies**, the canonical, UI-visible representation, when one issue must wait for another. Add an edge with `gh api --method POST repos/<owner>/<repo>/issues/<blocked>/dependencies/blocked_by -F issue_id=<blocker-db-id>`, where `<blocker-db-id>` is the blocker's numeric **database id** (`gh api repos/<owner>/<repo>/issues/<n> --jq .id`, _not_ the `#number` or `node_id`). GitHub reports `issue_dependencies_summary.blocked_by` (open blockers only, the live gate). Where dependencies aren't available, fall back to a `Blocked by: #<n>, #<n>` line at the top of the blocked issue's body.
- **Comment on an issue**: `gh issue comment <number> --body "..."`
- **Apply / remove labels**: `gh issue edit <number> --add-label "..."` / `--remove-label "..."`
- **Close**: `gh issue close <number> --comment "..."`

Infer the repo from `git remote -v`; `gh` does this automatically when run inside a clone.

## Issue bodies

An issue body has three sections, in this order:

1. `## Problem` says what happens now and what it costs. It names files and functions, not line numbers, because line numbers drift. A claim that comes only from reading code, without a live run, says that it is inferred. When a throwaway test confirmed the problem, its code goes into the section in a `<details>` block, with the control assertion that shows that the setup works.
2. `## Proposal` gives the change. When the change waits for a decision of the maintainer, the section is `## Decide` instead and lists the choices.
3. `## Done when` lists the tests and checks that show the work is done. A step that needs a live run or a captured game line says so. A refactor also names the test edits it allows, for example type-only edits where a test names a type that the refactor replaces. When the change alters behavior, make a trial of the whole change before you file the issue, or for an issue with `## Decide` once the maintainer has chosen. The trial covers the stored data too. Name the tests that fail. `mise run agents:worktree <ref> bash <script>` runs a script that makes the change and runs the tests in a throwaway worktree. Keep the script and its output in the scratchpad, because the worktree goes away. For a rename or a moved type, `rg` is enough. A refactor that turns a silent default into an error names the outcome for each caller, because that outcome is new behavior. A claim that a case is unreachable comes from a throwaway test that tried to reach it.

An issue that relies on a field of the Hypixel API names the field from Hypixel's documentation, with a made-up example. It also has an example of a player who lacks the field, for example because they turned the API off or never played that part, and says what the bridge shows then. When the documentation does not settle a point, the issue gives the maintainer a yes or no question to check, and stays `needs-triage` until the answer is in it. For any other outside API, the issue shows real samples, read with `curl`, without the names and UUIDs of players.

An issue whose proposal picks between behaviors that members or staff would notice gets `## Decide`, until the maintainer has chosen. An issue with `## Decide` gets `needs-triage`.

Before you file an issue, check each of its claims against the code yourself. Then it gets `ready-for-agent`, unless it is risky. An issue is risky when its change does one of these:

- It changes stored data.
- It touches several features.
- It can lose something or send it to the wrong place, such as a message, a role, or a notice.

A risky issue starts with `needs-triage`, and the subagent `issue-reviewer` reviews it. It gets `ready-for-agent` once the findings that hold are fixed. When a later edit changes what a risky issue proposes, or makes an issue risky, set it back to `needs-triage` until the subagent has reviewed the changed part and the findings that hold are fixed.

## PR bodies

A PR body uses the sections of `.github/pull_request_template.md`. That template takes precedence over the template of any skill.

- `## Description` says what changes and why, with `Closes #N`, and a tree, a diff sketch, or pseudocode of the change. Under it, `### Evidence` gives the test that fails before the change and passes after it, the result of the CI task that ran, and any measurement. `### Merge danger` names the door (one-way or two-way) and the blast radius.
- `## Breaking change` says "None" or describes the change.
- `## AI disclosure` says what the AI did. It names a review or a live check by the maintainer only after it happened.

A squash merge gives the changelog one line, from the PR title. When a PR holds several changes that players or operators notice, end the body with a block that Release Please reads in place of the title. It holds one Conventional Commits line for each change, the title's change first, with an empty line between them:

```text
BEGIN_COMMIT_OVERRIDE
feat(server): keep the settings when the bot is removed and comes back

fix(auto-link): forget after a day that Discord refused a member's DM
END_COMMIT_OVERRIDE
```

After the merge, a change to the block counts at the next run of the Release workflow.

The spec review checks each claim of the PR body against the diff, as it checks the issue.

## Pull requests as a triage surface

**PRs as a request surface: no.** _(Set to `yes` if this repo treats external PRs as feature requests; `/triage` reads this flag.)_

GitHub shares one number space across issues and PRs, so a bare `#42` may be either: resolve with `gh pr view 42` and fall back to `gh issue view 42`.

## When a skill says "publish to the issue tracker"

Create a GitHub issue.

## When a skill says "fetch the relevant ticket"

Read it as in **Read an issue** above.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a single issue with **child** issues as tickets.

- **Map**: a single issue labelled `wayfinder:map`, holding the Notes / Decisions-so-far / Fog body. `gh issue create --label wayfinder:map`.
- **Child ticket**: an issue linked to the map as a GitHub sub-issue (see **Make an issue a sub-issue of a parent**). Where sub-issues aren't enabled, add the child to a task list in the map body and put `Part of #<map>` at the top of the child body. Labels: `wayfinder:<type>` (`research`/`prototype`/`grilling`/`task`). Once claimed, the ticket is assigned to the driving dev.
- **Blocking**: as in **Blocking** under Conventions. A ticket is unblocked when every blocker is closed.
- **Frontier query**: list the map's open children (`gh issue list --state open`, scoped to the map's sub-issues / task list), drop any with an open blocker (`issue_dependencies_summary.blocked_by > 0`, or an open issue in the `Blocked by` line) or an assignee; first in map order wins.
- **Claim**: `gh issue edit <n> --add-assignee @me`, the session's first write.
- **Resolve**: `gh issue comment <n> --body "<answer>"`, then `gh issue close <n>`, then append a context pointer (gist + link) to the map's Decisions-so-far.
