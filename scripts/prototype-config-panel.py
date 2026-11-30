#!/usr/bin/env python3
# PROTOTYPE, throwaway: posts look-only variants of the /config panel (issue #34)
# to the admin channel from .env, so Discord draws the real components.
# The buttons and menus do nothing. Usage:
#   python3 scripts/prototype-config-panel.py [a|b|c|d|all]   post variants
#   python3 scripts/prototype-config-panel.py clean           delete what it posted
import json
import os
import sys
import urllib.request

API = "https://discord.com/api/v10"
POSTED = "/tmp/hybridge-PROTOTYPE-config-panel-messages.json"
CV2 = 1 << 15
GREEN, YELLOW, BLURPLE, GREY = 0x57F287, 0xFEE75C, 0x5865F2, 0x4F545C


def env():
    values = {}
    for line in open(".env"):
        line = line.strip()
        if line and not line.startswith("#") and "=" in line:
            key, value = line.split("=", 1)
            values[key] = value.strip().strip('"')
    return values


ENV = env()


def call(method, path, body=None):
    request = urllib.request.Request(
        API + path,
        method=method,
        data=json.dumps(body).encode() if body is not None else None,
        headers={
            "Authorization": "Bot " + ENV["HYBRIDGE__DISCORD__TOKEN"],
            "Content-Type": "application/json",
            "User-Agent": "DiscordBot (prototype, 0)",
        },
    )
    try:
        with urllib.request.urlopen(request) as response:
            data = response.read()
            return json.loads(data) if data else None
    except urllib.error.HTTPError as err:
        sys.exit(f"{method} {path}: {err.code} {err.read().decode()[:2000]}")


# Components V2 building blocks.
def text(content):
    return {"type": 10, "content": content}


def sep(divider=True, big=False):
    return {"type": 14, "divider": divider, "spacing": 2 if big else 1}


def button(label, custom_id, style=2, emoji=None, disabled=False):
    b = {"type": 2, "style": style, "label": label, "custom_id": custom_id, "disabled": disabled}
    if emoji:
        b["emoji"] = {"name": emoji}
    return b


def section(content, accessory):
    return {"type": 9, "components": [text(content)], "accessory": accessory}


def row(*components):
    return {"type": 1, "components": list(components)}


def container(components, color):
    return {"type": 17, "accent_color": color, "components": components}


def thumb(url):
    return {"type": 11, "media": {"url": url}}


# Real channels and roles from the test server, so the mentions draw as Discord shows them.
admin = ENV["HYBRIDGE__DISCORD__ADMIN_CHANNEL"]
guild_ch = ENV["HYBRIDGE__DISCORD__GUILD_CHANNEL"]
officer_ch = ENV.get("HYBRIDGE__DISCORD__OFFICER_CHANNEL", "")
operator_roles = [r.strip() for r in ENV.get("HYBRIDGE__DISCORD__OPERATOR_ROLES", "").split(",") if r.strip()]
server = call("GET", f"/channels/{admin}")["guild_id"]
roles = [r for r in call("GET", f"/guilds/{server}/roles") if r["id"] != server and not r["managed"]]
me = call("GET", "/users/@me")
avatar = (
    f"https://cdn.discordapp.com/avatars/{me['id']}/{me['avatar']}.png?size=128"
    if me.get("avatar")
    else "https://cdn.discordapp.com/embed/avatars/0.png"
)
role = lambda i: f"<@&{roles[i % len(roles)]['id']}>" if roles else "@Role"
operators = " ".join(f"<@&{r}>" for r in operator_roles) or role(0)
officer = f"<#{officer_ch}>" if officer_ch else "none"
user = f"<@{me['id']}>"


def label(name, note):
    return text(f"-# PROTOTYPE · Variant {name}: {note}")


# A: the agreed mockup. One container, a section per area with Edit beside it.
def variant_a():
    return [
        label("A", "the agreed layout, one container, Edit beside each area"),
        container(
            [
                section(
                    "## ⚙️ hybridge settings\n✅ Relaying guild chat · ⚠️ Bot lacks **Manage Roles**",
                    thumb(avatar),
                ),
                sep(big=True),
                section(
                    f"### 💬 Channels\nGuild <#{guild_ch}> · Officer {officer}\nAdmin <#{admin}> · Activity *same as guild*",
                    button("Edit", "a:channels"),
                ),
                sep(),
                section(f"### 🛡️ Access\nOfficers {role(1)} · Operators {operators}", button("Edit", "a:access")),
                sep(),
                section(
                    f"### 🎭 Role sync\nLinked {role(2)} · Member *none* · Ranks **3 of 5**\nNicknames **on**",
                    button("Edit", "a:roles"),
                ),
                sep(),
                section(
                    "### 📨 Relay\nPrefix `!` 🔒 · Links **Pridge** · Blocked **12 words**\n-# 🔒 Prefix set by `HYBRIDGE__COMMANDS__PREFIX`",
                    button("Edit", "a:relay"),
                ),
                sep(),
                section("### 📣 Guild activity\nPosting **on**", button("Edit", "a:activity")),
                sep(),
                section("### 🔑 Hypixel\nAPI key **working**", button("Details", "a:hypixel")),
                sep(big=True),
                text(
                    f"-# **Recent**\n-# {user} set Officer chat to {officer} · <t:1764500000:R>\n-# {user} turned on nickname sync · <t:1764490000:R>"
                ),
            ],
            BLURPLE,
        ),
    ]


# B: one card per area, each with its own color, and a status card on top.
def variant_b():
    def card(title, body, color, *buttons):
        return container([text(f"### {title}\n{body}"), row(*buttons)], color)

    return [
        label("B", "a card per area, colors carry the state"),
        container(
            [section("## ⚙️ hybridge settings\n✅ Relaying · ⚠️ 1 problem: bot lacks **Manage Roles**", thumb(avatar))],
            YELLOW,
        ),
        card(
            "💬 Channels",
            f"Guild <#{guild_ch}>\nOfficer {officer}\nAdmin <#{admin}>",
            GREEN,
            button("Edit channels", "b:channels", 1),
        ),
        card(
            "🎭 Role sync",
            f"Linked {role(2)} · Member *none* · Ranks 3 of 5\n⚠️ Needs **Manage Roles** to work",
            YELLOW,
            button("Edit role sync", "b:roles", 1),
            button("Nicknames: on", "b:nick", 3, "✔️"),
        ),
        card(
            "📨 Relay",
            "Prefix `!` 🔒 · Links Pridge · Blocked 12 words",
            GREY,
            button("Edit relay", "b:relay", 1),
            button("Blocked words", "b:words", 2, "🙈"),
        ),
    ]


# C: navigation by a menu; the overview is a short summary and the area opens in place.
def variant_c():
    nav = {
        "type": 3,
        "custom_id": "c:nav",
        "placeholder": "Open an area…",
        "options": [
            {"label": "Channels", "value": "channels", "emoji": {"name": "💬"}, "description": "Guild, officer, admin, activity"},
            {"label": "Access", "value": "access", "emoji": {"name": "🛡️"}, "description": "Officer and operator roles"},
            {"label": "Role sync", "value": "roles", "emoji": {"name": "🎭"}, "description": "Linked, member, rank roles, nicknames"},
            {"label": "Relay", "value": "relay", "emoji": {"name": "📨"}, "description": "Prefix, links, blocked words"},
            {"label": "Guild activity", "value": "activity", "emoji": {"name": "📣"}},
            {"label": "Hypixel", "value": "hypixel", "emoji": {"name": "🔑"}},
        ],
    }
    return [
        label("C", "a compact summary, areas opened from a menu"),
        container(
            [
                section(
                    "## ⚙️ hybridge settings\n"
                    "✅ Relaying · ⚠️ Bot lacks **Manage Roles**\n\n"
                    f"💬 <#{guild_ch}> · 🛡️ 2 roles · 🎭 3 of 5 ranks · 📨 `!` · 🔑 working",
                    thumb(avatar),
                ),
                row(nav),
            ],
            BLURPLE,
        ),
    ]


# D: what an area page looks like after Edit: pickers in place, with Back and reset.
def variant_d():
    def picker(custom_id, placeholder, default, kinds=(0,)):
        menu = {
            "type": 8,
            "custom_id": custom_id,
            "placeholder": placeholder,
            "channel_types": list(kinds),
            "min_values": 0,
            "max_values": 1,
        }
        if default:
            menu["default_values"] = [{"id": default, "type": "channel"}]
        return row(menu)

    roles_menu = {
        "type": 6,
        "custom_id": "d:officers",
        "placeholder": "Officer roles",
        "min_values": 0,
        "max_values": 5,
    }
    if roles:
        roles_menu["default_values"] = [{"id": roles[1 % len(roles)]["id"], "type": "role"}]
    return [
        label("D", "an area page after Edit, pickers in place (Channels, then Access)"),
        container(
            [
                text("## 💬 Channels\nPick a channel, or clear the menu for none. Changes apply at once."),
                sep(),
                text("**Guild chat** · required for the relay"),
                picker("d:guild", "Guild chat channel", guild_ch),
                text("**Officer chat** · without it, officer chat is not relayed"),
                picker("d:officer", "Officer chat channel", officer_ch),
                text("**Admin** · alerts and audit entries"),
                picker("d:admin", "Admin channel", admin),
                text("**Guild activity** · empty means the guild chat channel"),
                picker("d:activity", "Same as guild chat", None),
                sep(big=True),
                row(button("Back", "d:back", 2, "⬅️"), button("Reset all to defaults", "d:reset", 4)),
            ],
            BLURPLE,
        ),
        container(
            [
                text("## 🛡️ Access"),
                text("**Officer roles** · officer chat and officer commands"),
                row(roles_menu),
                text("**Operator roles** 🔒\n-# Set by `HYBRIDGE__DISCORD__OPERATOR_ROLES`, so it cannot change here."),
                sep(big=True),
                row(button("Back", "d:back2", 2, "⬅️")),
            ],
            BLURPLE,
        ),
    ]


# E: a panel after 10 idle minutes: no controls, only what changed.
def variant_e():
    return [
        label("E", "a closed panel after 10 idle minutes"),
        container(
            [
                text(
                    f"### ⚙️ Settings panel closed\n{user} changed 3 settings:\n"
                    f"- Officer chat: *none* → {officer}\n- Nickname sync: off → **on**\n- Blocked words: **+2**, **−1**\n"
                    "-# Run `/config` to open it again."
                ),
            ],
            GREY,
        ),
    ]


VARIANTS = {"a": variant_a, "b": variant_b, "c": variant_c, "d": variant_d, "e": variant_e}


def post(components):
    message = call(
        "POST",
        f"/channels/{admin}/messages",
        {"flags": CV2, "components": components, "allowed_mentions": {"parse": []}},
    )
    return message["id"]


def main():
    choice = sys.argv[1] if len(sys.argv) > 1 else "all"
    try:
        posted = json.load(open(POSTED))
    except (OSError, ValueError):
        posted = []
    if choice == "clean":
        for message in posted:
            call("DELETE", f"/channels/{admin}/messages/{message}")
        json.dump([], open(POSTED, "w"))
        print(f"deleted {len(posted)} messages")
        return
    names = VARIANTS if choice == "all" else [choice]
    for name in names:
        posted.append(post(VARIANTS[name]()))
        print(f"posted variant {name.upper()}")
    json.dump(posted, open(POSTED, "w"))


main()
