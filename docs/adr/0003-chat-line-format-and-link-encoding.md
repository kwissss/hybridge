# Chat line format and link encoding

The bridge account sends each relayed Discord message as `<author>: <message>`. Most client mods that reformat bridge messages already parse this form, for example Pridge, DulkirMod, FishMod, and AlpakaAddons. No shared community standard exists. Hypixel filters raw URLs, so every message carries plain URLs internally, and link encoding is a separate output step. v1 has two encoders. `pridge` is the default and gives clickable links and image previews in the Pridge mod. `none` replaces each URL with a placeholder.

The bridge removes known tracking parameters before encoding and puts encoded links at the end of the line. When the text and the links do not fit in one in-game message, the links that do not fit become `[link]` or `[image]`. Only text splits across lines, with the `➩` marker. Every player in guild chat sees the same text, so this length budget protects players who have no mod.

## Considered Options

- STuF, the encoding that other bridges use: rejected. Its custom license lets the author change the terms without notice. It does not shorten links. Only ChatTriggers modules for 1.8.9 decode it, and SkyBlock players no longer use 1.8.9.
