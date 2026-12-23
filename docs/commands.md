# Commands

Each command is a slash command on Discord. A command without a `/` in the table also works with the prefix `!`, in the game and in the bridge channels, for example `!online`. `invite` takes the prefix too, but only in the bridge channels.

| Command                                                                             | What it does                                                                                                                            |
| ----------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| `level [player]`                                                                    | shows a SkyBlock level                                                                                                                  |
| `skills <player> [skill]`, `catacombs <player> [class]`, `slayer <player> [slayer]` | shows skills, Catacombs, or slayer levels                                                                                               |
| `online [rank] [count]`                                                             | lists the online guild members on Discord, in the guild channel for the prefix in the game, and tells the game only how many are online |
| `/list`                                                                             | lists every guild member by rank                                                                                                        |
| `boop <player>`                                                                     | boops a player on Hypixel                                                                                                               |
| `status`                                                                            | shows the connections, the uptime, and the version                                                                                      |
| `help`                                                                              | lists the commands                                                                                                                      |
| `/config [area]`                                                                    | opens the settings panel                                                                                                                |
| `/reconnect`, `/logout`                                                             | starts a new Minecraft session, or logs the bridge account out, for admins                                                              |
| `/mute`, `/unmute`, `/invite`, `/kick`, `/promote`, `/demote`, `/setrank`           | runs the guild command, for officers                                                                                                    |
| `/accept <player>`                                                                  | accepts a join request, for officers                                                                                                    |
| `/ban <player> <reason> [duration]`, `/unban <player>`                              | bans or unbans a player, for officers                                                                                                   |
| `/join <guild>`, `/leave`                                                           | joins or leaves a guild, for admins                                                                                                     |
| `/guildinfo`, `/quest`, `/top [period]`, `/member <player>`                         | shows guild information                                                                                                                 |
| `/history`, `/log`, `/slow`                                                         | shows the guild history or the audit log, or turns slow chat on or off, for officers                                                    |
| `/link [player]`, `/unlink`                                                         | links or unlinks your Minecraft account                                                                                                 |
| `inactivity <duration> [reason]`, `back [player]`                                   | starts or ends an inactivity notice                                                                                                     |
| `/forcelink <member> <player>`                                                      | links a member without proof, for admins                                                                                                |

An admin can turn off the commands in the game with the setting `commands.in_game`. Players can still link their account with a code in guild chat then, but only Discord confirms the link.

## Raw commands

With `HYBRIDGE__DEBUG__RAW_COMMANDS=true`, admins also have `/raw <line>`. It sends any line into the game, such as `/raw g online`, and shows the lines that came back in the next 2 seconds. An admin can then also disband the guild or give it away, so use it only on a test install.

## Permissions

Officers and admins are the members with the roles in the settings `discord.officer_roles` and `discord.admin_roles`. Command permissions in `/config` turn single officer commands on or off for a Discord role, and can also give a role `/forcelink`.

On the Limits page of `/config`, an admin can make a kick, a ban, or a demotion wait until another officer or an admin approves it. Then one officer account alone cannot kick, ban, or demote anyone.
