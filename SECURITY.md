# Security policy

## Supported versions

Hybridge has no release yet. After the first release, only the latest release gets security fixes. A fix comes in a new release, so upgrade to it.

## Report a vulnerability

Report a vulnerability privately. Do not open a public issue, discussion, or pull request for it.

1. Open the Hybridge repository on GitHub.
2. Open the "Security and quality" tab. If you do not see the tab, open the "..." menu and select "Security and quality".
3. Click "Report a vulnerability".
4. Fill in the form, then click "Submit report".

Only the maintainers can see the report. GitHub explains the steps in [Privately reporting a security vulnerability](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability).

## What to include

- The Hybridge version, image tag, or commit, and whether you run it with Docker Compose or the Helm chart.
- What an attacker can do, and what they need first, for example a Discord role, a guild rank, or access to the host.
- The steps to reproduce the problem, with the commands, chat lines, or configuration that you used.
- The logs that show the problem. Before you add them, remove tokens, keys, and the names and chat of players who did not agree to share them.

## Scope

These are in scope:

- The Hybridge bridge itself, including how it handles chat from the game, Discord commands, and the `/config` panel.
- The container image `ghcr.io/kwissss/hybridge` and the Helm chart in `charts/hybridge`.
- The secrets that Hybridge holds: the Discord bot token, the Hypixel API key, and the Microsoft refresh token of the bridge account.
- The database `hybridge.db`, which holds the refresh token, the settings, and the links between Discord users and players.

These are out of scope:

- A vulnerability in Hypixel, Discord, Minecraft, or a Microsoft account. Report it to that service.
- A vulnerability in a dependency that does not affect Hybridge. Report it to the dependency. If it does affect Hybridge, report it here too.
