# Setup

Hybridge needs a Minecraft account and a Discord bot. A Hypixel API key is optional.

## Bridge account

The bridge account is the Minecraft account that Hybridge logs in with.

> [!WARNING]
> Do not use your own account. Hypixel can ban a bridge account.

1. In the game, set the language of the account to English, and keep its guild join and leave notifications on.
2. Start Hybridge, and run `/config` on Discord. The first page shows a checklist until the setup is done.
3. Press Log in. Only you can see the reply with the Microsoft login link, but the log has the link too.
4. Open the link, and log in with the bridge account. The link works for 15 minutes. After that, Hybridge posts a new one in the log channel. Without a log channel, press Log in again.
5. Invite the account to your guild. Hybridge accepts its first invitation by itself. If the account was in a guild before, an admin must press Accept in the log channel.
6. Give the account a guild rank, as the next section describes.

To keep Hypixel from muting the account, Hybridge cuts a Discord message to four lines in the game, and breaks up numbers that look like an IP address.

### Guild rank

Hypixel lets a rank kick, mute, promote, and demote members only up to its own rank. So give the bridge account the highest rank below Guild Master. Then turn on the permissions that you need with `/g permissions` in the game:

| Permission        | Needed for                                                 |
| ----------------- | ---------------------------------------------------------- |
| Officer Chat      | the officer channel                                        |
| Invite members    | `/invite`, `/accept`, auto-accept, and the waitlist offers |
| Kick Members      | `/kick`, the purge, and the kick of a banned player        |
| Mute Members      | `/mute` and `/unmute`                                      |
| Change ranks      | `/promote`, `/demote`, `/setrank`, and automatic ranks     |
| Modify Guild MOTD | the MOTD page                                              |
| Audit Log         | `/log`                                                     |

Start with only Officer Chat. When the relay works, add the permissions for the features that you want. Until then, `/config` shows those features as disabled and names the missing permission.

## Discord bot

1. In the [Discord Developer Portal](https://discord.com/developers/applications), click New Application. Type a name, accept the terms, and click Create.
2. Make the application private, so that only you can add the bot to a server. Otherwise, someone else could run `/config` first and make their server the bridge's server.
   1. On the Installation page, turn off User Install.
   2. On the same page, set Install Link to None. Discord does not let an application with an install link become private.
   3. On the Bot page, turn off Public Bot.
3. On the Bot page, under Privileged Gateway Intents, turn on the Message Content intent. The Server Members intent is optional: with it, a linked member who rejoins the server gets their roles and nickname back at once, and the Link members page also suggests server members who have the same name as the player. Restart Hybridge after you turn it on.
4. On the Bot page, click Reset Token, and copy the token. Discord shows it only once. Hybridge reads it from `HYBRIDGE__DISCORD__TOKEN`.
5. On the OAuth2 page, under OAuth2 URL Generator, tick the scope `bot`. Then tick these bot permissions: View Channels, Send Messages, Read Message History, Add Reactions, Embed Links, Attach Files, Manage Webhooks, Manage Roles, and Manage Nicknames. The generated URL then ends in `permissions=939641920&integration_type=0&scope=bot`.
6. Open the generated URL, and add the bot to your server.
7. If a bridge channel is private, add the bot's role to the channel, and allow View Channel.
8. If you want role sync, move the bot's role above the roles that it gives.

The bot also runs with fewer permissions. Without Manage Webhooks, it cannot post chat lines as the player, so it posts them as cards and sends an alert. Without Attach Files, cards have no large head. Without Embed Links, a link in a chat line that is posted as the player has no preview.

`/config` shows each feature that is disabled because the bot lacks a permission or a channel.

## Hypixel API key

SkyBlock lookups, `!seen`, `/link` with a player name, and guild data, such as guild experience and join dates, need an API key. Register a Personal application in the [Hypixel Developer Dashboard](https://developer.hypixel.net/), and set its key in `HYBRIDGE__HYPIXEL__API_KEY`. For guild data, the guild owner must register the key.

When a member changes their Minecraft name, Hypixel's member list can show the old name for a while. Without an API key, Hybridge can then take the guild member role and the rank roles from that member. They come back once the list has the new name.
