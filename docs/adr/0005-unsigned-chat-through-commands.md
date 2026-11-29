# Unsigned chat through chat commands

The bridge account writes into guild chat and officer chat only with the `/gc` and `/oc` command packets. Command packets carry no chat signature, but azalea signs every plain chat packet with the account's chat key. Signed messages can be reported to Mojang, and a report can ban the bridge account from multiplayer.

## Considered Options

- `/chat guild` with plain chat: rejected. It saves three characters per line, but azalea signs plain chat. Hypixel can also reset the chat channel, for example on a move to another server, and plain chat then goes to the wrong chat or nowhere.
