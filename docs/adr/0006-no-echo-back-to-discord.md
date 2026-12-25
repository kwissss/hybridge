# No echo goes back to Discord

The bridge drops every guild chat and officer chat line that the bridge account wrote, its echo. Relayed Discord messages and command replies therefore never return to a bridge channel through the game. When a reply to an in-game command must appear on Discord, the core posts it there itself.

The echo still says when. The Discord post of a reply waits in the send queue with the line of the reply, and the core posts it when Hypixel shows that line back. So Discord shows an answer when the game does, and after the reaction and the reply of a refused message that went ahead of it. The echo is only the signal: the core posts its own text, never the text of the echo, and it takes the echo for the answer to the line that is on its way, as the send queue does for every chat line. The post is never lost. When the queue is done with the line in another way, the post goes out then: Hypixel refuses the line for good, no answer comes within 3 seconds, the line gets too old, the connection is lost, or the bridge stops. The answer of a slash command does not wait, because Discord wants it within 3 seconds.

## Considered Options

- Matching each echo against the text that the bridge sent: rejected. Hypixel can change the text, for example when it drops characters that the game cannot show. Each miss would post a Discord message a second time.
