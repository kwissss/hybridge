# Chat line format and link encoding

The bridge account sends each relayed Discord message as `<author>: <message>`. Most client mods that reformat bridge messages already parse this form, for example Pridge, DulkirMod, FishMod, and AlpakaAddons. No shared community standard exists. Hypixel filters raw URLs, so every message carries plain URLs internally, and link encoding is a separate output step. v1 has two encoders. `pridge` is the default and gives clickable links and image previews in the Pridge mod. `none` replaces each URL with a placeholder.

The bridge removes known tracking parameters before encoding and puts encoded links at the end of the line. When the text and the links do not fit in one in-game message, the links that do not fit become `[link]` or `[image]`. Only text splits across lines, with the `➩` marker. Every player in guild chat sees the same text, so this length budget protects players who have no mod.

The budget counts bytes, not characters: a command such as `gc <text>` holds at most 255 bytes of UTF-8. Hypixel closes the connection for a longer command, which live tests confirmed: Hypixel accepted a command of 255 bytes and closed the connection with "Chat message too long" for one of 256 bytes. A second live test confirmed that the limit counts bytes, not characters: Hypixel closed the connection for a line of 244 characters and 504 bytes, and it accepted a line of the same characters in 161 bytes. When text splits, every part except the last ends with `➩`, and every part except the first starts with it. Pridge joins a part that ends with the marker to the next part, and it shows the whole message at a part that starts with the marker but does not end with it. So the leading marker is part of the contract with Pridge. A space at a break stays next to a marker, because Pridge trims each part.

## Considered Options

- STuF, the encoding that other bridges use: rejected. Its custom license lets the author change the terms without notice. It does not shorten links. Only ChatTriggers modules for 1.8.9 decode it, and SkyBlock players no longer use 1.8.9.
