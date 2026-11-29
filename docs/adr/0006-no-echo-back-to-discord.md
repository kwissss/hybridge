# No echo goes back to Discord

The bridge drops every guild chat and officer chat line that the bridge account wrote, its echo. Relayed Discord messages and command replies therefore never return to a bridge channel through the game. When a reply to an in-game command must appear on Discord, the core posts it there itself.

## Considered Options

- Matching each echo against the text that the bridge sent: rejected. Hypixel can change the text, for example when it drops characters that the game cannot show. Each miss would post a Discord message a second time.
