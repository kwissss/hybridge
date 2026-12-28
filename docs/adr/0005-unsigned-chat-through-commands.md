# Unsigned chat through chat commands

The bridge account writes into guild chat and officer chat only with the `/gc` and `/oc` command packets. Command packets carry no chat signature, but a client with a chat signing key signs every plain chat packet. Signed messages can be reported to Mojang, and a report can ban the bridge account from multiplayer.

The bridge requests no chat signing key. `client_builder` in `src/minecraft.rs` disables azalea's `ChatSigningPlugin`, which would fetch a key from Mojang after each login and again when it expires, and send a chat session to Hypixel. A plain chat packet would go out unsigned too.

## Considered Options

- `/chat guild` with plain chat: rejected. It saves three characters per line, but plain chat is the chat that a client signs. Hypixel can also reset the chat channel, for example on a move to another server, and plain chat then goes to the wrong chat or nowhere.
