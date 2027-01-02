# Setup

Hybridge needs a Minecraft account and a Discord bot. The keys for the Hypixel API are optional.

## Discord bot

1. In the [Discord Developer Portal](https://discord.com/developers/applications), click New Application. Type a name, accept the terms, and click Create.
2. Make the application private, so that only you can add the bot to a server. Otherwise, someone else could run `/config` first and make their server the bridge's server.
   1. On the Installation page, turn off User Install.
   2. On the same page, set Install Link to None. Discord does not let an application with an install link become private.
   3. On the Bot page, turn off Public Bot.
3. On the Bot page, under Privileged Gateway Intents, turn on the Message Content intent. The Server Members intent is optional: with it, a linked member who rejoins the server gets their roles and nickname back at once, [auto-link](configuration.md#settings) links a player who joins the server later at once instead of within an hour, and the Link members page also suggests server members who have the same name as the player. On a server with more than 10,000 members, that page finds only members whose username or nickname starts with the player's Minecraft name, or with the Discord name on a Hypixel profile that it read. If Hybridge runs already, restart it.
4. On the Bot page, click Reset Token, and copy the token. Discord shows it only once, so keep it for the start of Hybridge, which the next section describes.
5. On the OAuth2 page, under OAuth2 URL Generator, tick the scope `bot`. Then tick these bot permissions: View Channels, Send Messages, Read Message History, Add Reactions, Embed Links, Attach Files, Manage Webhooks, Manage Roles, and Manage Nicknames. The generated URL then ends in `permissions=939641920&integration_type=0&scope=bot`.
6. Open the generated URL, and add the bot to your server.
7. If a bridge channel is private, add the bot's role to the channel, and allow View Channel.
8. If you want role sync, move the bot's role above the roles that it gives.

The bot also runs with fewer permissions. Without Manage Webhooks, it cannot post chat lines as the player, so it posts them as cards and sends an alert. Without Attach Files, cards have no large head. Without Embed Links, a link in a chat line that is posted as the player has no preview.

`/config` shows each feature that is disabled because the bot lacks a permission or a channel.

## Bridge account

The bridge account is the Minecraft account that Hybridge logs in with.

> [!WARNING]
> Do not use your own account. Hypixel can ban a bridge account.

1. Start Hybridge with [Docker Compose](../README.md#docker-compose) or on [Kubernetes](../README.md#kubernetes).
2. Run `/config` on your Discord server. The first page shows a checklist until the setup is done. If the bot is offline there, see [The bot stays offline](#the-bot-stays-offline).
3. Press Log in. Only you can see the reply with the Microsoft login link, but the log has the link too.
4. Open the link in a private browser window, and log in with the bridge account, not your own. The link works for 15 minutes, and then Hybridge posts a new one in the log channel. Without a log channel, press Log in again. If you logged in with the wrong account, pick an admin role that you have under Access in `/config`, and run `/logout` to get a new link.
5. Invite the account to your guild. Hybridge accepts its first invitation by itself. If the account was in a guild before, set a log channel in `/config` before you invite it, and then press Accept there.
6. On the first page of `/config`, pick the guild channel. Guild chat shows there, and messages there go to the game.
7. Give the account a guild rank, as the next section describes.

Hybridge sets the language of the account to English at a login, if it is another one. It also turns the guild join and leave notifications of the account on, once it saw three members in the game without a notice of their login.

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

### Another guild

If the bridge account is in another guild than before, the members of the old guild keep their roles and records until an admin confirms the new one. Until then, chat works, and Hybridge kicks, invites, and promotes nobody.

- If the new guild is the right one, press Confirm guild in the log channel or on the first page of `/config`. Everyone who isn't in it then loses their guild roles and records.
- If the account is in the wrong guild, run `/leave`, and invite the account to your guild again.
- If Hybridge can't read which guild the account is in, but you know that it is still in yours, press Confirm guild on the first page of `/config`.

## The bot stays offline

When Discord refuses the bot, Hybridge keeps running, so `docker compose ps` shows no problem. The log names the cause. Show it with one of these commands, where `<fullname>` is the name of the Deployment, such as `hybridge`. With `controller.type: statefulset`, use `statefulset/<fullname>`:

```sh
docker compose logs hybridge
kubectl logs deployment/<fullname>
```

The two usual causes are:

- `Discord refused the bot token`: the token is wrong or no longer works. On the Bot page, click Reset Token, and put the new token into the file `discord-token` or the Secret. The file belongs to the container user, so change it with `sudo`.
- `Discord refused the bot's intents`: the Message Content intent is off. Turn it on, as step 3 of [Discord bot](#discord-bot) describes.

Hybridge does not try again by itself. So restart it with `docker compose restart` or `kubectl rollout restart deployment/<fullname>`.

## Hypixel keys

SkyBlock lookups, `!seen`, `!guildof`, `!guild`, `/link` with a player name, auto-link, automatic ranks, and guild data, such as guild experience and join dates, need a key for the Hypixel API. Hypixel has two kinds that Hybridge uses, and both come from the [Hypixel Developer Dashboard](https://developer.hypixel.net/):

| Key       | Who makes it                            | What it reads                                            | Variable                       |
| --------- | --------------------------------------- | -------------------------------------------------------- | ------------------------------ |
| Guild key | the guild owner, as a Guild application | the guild and its members                                | `HYBRIDGE__HYPIXEL__GUILD_KEY` |
| API key   | an admin, as a Personal application     | players outside the guild, such as those who ask to join | `HYBRIDGE__HYPIXEL__API_KEY`   |

1. Ask the guild owner to make a Guild application and to give you its key. A guild can have one key, and only the guild owner can manage it.
2. If Hybridge should also look up players outside the guild, register a Personal application.
3. Put each key into its variable on the host, and restart Hybridge. Never put a key into a chat, an issue, or a published file.

`/config` shows the state of each key on the Bridge page.

> [!IMPORTANT]
> Without a Guild key, Hybridge uses the API key for the guild and its members too. [Hypixel's policy](https://developer.hypixel.net/policies/) does not allow that, so set a Guild key as soon as the guild owner can make one.

The policy also says "Use one application per project". It does not say whether a bridge with both keys breaks that, so decide for yourself whether to set both.

Automatic ranks need one of the two keys, so a Guild key is enough. Without a key, they are off, and nobody can change their rules in `/config`. Hybridge keeps the rules, and the grace periods run on. Once a key is set, the first daily run demotes a member whose grace period ended meanwhile, if they still don't meet the coleweight place of their rank.

With only a Guild key, Hybridge can't check the SkyBlock level of a player who is outside the guild. The waitlist then takes players without that check, and join requests with a minimum level go to the officers.

When a member changes their Minecraft name, Hypixel's member list can show the old name for a while. Without a key, Hybridge can then take the guild member role and the rank roles from that member. They come back once the list has the new name.

## Link message

Members can link their account and check their rank with buttons in a channel:

1. Make a channel that members can read, and let the bot view it and send messages there.
2. On the Role sync page of `/config`, pick it as the link channel. Hybridge then posts [the link message](configuration.md#settings) there.
