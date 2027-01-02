use super::account_leaves::LEFT;
use super::feature_permissions::channels;
use super::logout::admin_slash;
use super::moderation::{press, submit};
use super::panel::{member_press, open, panel_press, text};
use super::setup::{redrawn, top};
use super::*;

const MUTED: &str = "Your mute will expire in 6d 23h 59m";

// The bridge is set up and connected, and nothing needs attention.
fn working_core() -> (Core, Instant) {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    (core, now)
}

// The one panel that the core edited.
fn edited(actions: &[Action]) -> Panel {
    let [(_, panel)] = redrawn(actions)[..] else {
        panic!("{actions:?}");
    };
    panel.clone()
}

const WORKING: &str = "## Quiet Harbor Lanterns\n\
    -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
    ---\n\
    -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
    -# 🟢 Guild chat goes to <#42>\n\
    ---";

#[test]
fn an_open_overview_shows_a_mute_of_the_bridge_account_until_it_can_speak_again() {
    let (mut core, now) = working_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    let before = open(&mut core, now);
    assert_eq!((top(&before).as_str(), before.color), (WORKING, BLURPLE));

    let muted = edited(&core.handle(line(MUTED), at(1)));
    assert_eq!(
        top(&muted),
        "## Quiet Harbor Lanterns\n\
        -# Hybridge settings · Level 0 · 2/125 members · 2 online · since <t:1795898220:D>\n\
        ---\n\
        -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
        🔴 Guild chat is one-way: the account is muted\n\
        ---\n\
        **⚠️ NEEDS ATTENTION**\n\
        ↳ ⚠️ **The bridge account is muted,** so Discord messages don't reach the game.\n\
        ---"
    );
    assert_eq!(muted.color, YELLOW);

    let after = edited(&core.handle(line(ONLINE_LINE_BACK), at(301)));
    assert_eq!((top(&after).as_str(), after.color), (WORKING, BLURPLE));
}

const BANNED: &str = "You are permanently banned from this server!";
const BAN: &str = "The bridge account is banned, so Hybridge stops reconnecting. Use /reconnect after the ban ends.";

fn closed(core: &mut Core, reason: &str, now: Instant) -> Vec<Action> {
    core.handle(Event::Closed(reason.into()), now);
    core.handle(Event::Disconnected(Side::Minecraft), now)
}

fn reconnect(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(slash_with_roles("reconnect", 7, "t9", &[ADMIN_ROLE]), now)
}

// The two status lines of the overview.
fn status_lines(panel: &Panel) -> String {
    let top = top(panel);
    let block = top.split("\n---\n").nth(1);
    let block = block.unwrap_or_else(|| panic!("{top}"));
    block.trim_end_matches("\n---").into()
}

const NOT_CONNECTED: &str = "🔴 Not connected to Hypixel\n\
    🔴 Guild chat is off: not connected to Hypixel";

#[test]
fn an_open_overview_says_why_the_bridge_stopped_reconnecting_until_reconnect() {
    let version = "This version of Minecraft is disabled on Hypixel.";
    let reasons = [
        (BANNED, BAN),
        (
            "You logged in from another location!",
            "The bridge account logged in somewhere else, such as in another bridge, so Hybridge stops reconnecting. End the other login, then use /reconnect.",
        ),
        (
            version,
            "Hypixel does not accept the Minecraft version of this Hybridge release, so Hybridge stops reconnecting. Update Hybridge, then restart it.",
        ),
    ];
    for (reason, shown) in reasons {
        let (mut core, now) = working_core();
        let at = |seconds| now + Duration::from_secs(seconds);
        open(&mut core, now);
        let stopped = edited(&closed(&mut core, reason, at(5)));
        assert_eq!(
            status_lines(&stopped),
            format!("🔴 {shown}\n🔴 Guild chat is off: not connected to Hypixel")
        );
        assert_eq!(stopped.color, YELLOW, "{reason}");
        let started = edited(&reconnect(&mut core, at(60)));
        assert_eq!(status_lines(&started), NOT_CONNECTED, "{reason}");
        let connected = edited(&core.handle(Event::Connected(Side::Minecraft), at(65)));
        assert_eq!(top(&connected), WORKING, "{reason}");
    }
}

#[test]
fn an_outage_that_the_bridge_recovers_from_shows_no_stop_reason() {
    let (mut core, now) = working_core();
    open(&mut core, now);
    let reason = "You were kicked whilst connecting to lobby";
    let down = edited(&closed(&mut core, reason, now + Duration::from_secs(5)));
    assert_eq!(status_lines(&down), NOT_CONNECTED);
}

#[test]
fn an_open_bridge_page_says_why_the_bridge_stopped_reconnecting_until_reconnect() {
    let (mut core, now) = working_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(
        member_press("open:bridge_topic", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let stopped = text(&edited(&closed(&mut core, BANNED, at(5))));
    let account = |connection: &str| {
        format!(
            "\nBridge account **TIDEWATERRRRRRRR**\n{connection}\nGuild **Quiet Harbor Lanterns**\n"
        )
    };
    assert!(stopped.contains(&account(BAN)), "{stopped}");
    let started = text(&edited(&reconnect(&mut core, at(60))));
    assert!(
        started.contains(&account("Not connected to Hypixel")),
        "{started}"
    );
}

// A restart during a ban: the login fails at once, so Hypixel shows no guild, and the checklist
// takes the place of the status lines.
#[test]
fn the_setup_checklist_says_why_the_bridge_stopped_reconnecting() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    closed(&mut core, BANNED, now);
    let checklist = "### Setup · 2 of 3 done\n\
        ✅ Logged in as **TIDEWATERRRRRRRR**\n\
        ⬜ Invite **TIDEWATERRRRRRRR** to your guild\n\
        -# Run `/g invite TIDEWATERRRRRRRR` in the game\n\
        ✅ Guild channel <#42>";
    let stopped = open(&mut core, now);
    assert_eq!(
        top(&stopped),
        format!("## Hybridge settings\n---\n🔴 {BAN}\n{checklist}\n---")
    );
    let started = edited(&reconnect(&mut core, now + Duration::from_secs(5)));
    assert_eq!(
        top(&started),
        format!("## Hybridge settings\n---\n{checklist}\n---")
    );
}

// The facts of the /status card up to the uptime, and its color.
fn status(core: &mut Core, id: u64, at: Instant) -> (String, u32) {
    let answered = core.handle(slash("status", id, "t2"), at);
    let [
        Action::Respond {
            response: Response::Card(card),
            ..
        },
        ..,
    ] = &answered[..]
    else {
        panic!("{answered:?}");
    };
    let (states, _) = card.sections[1].split_once("\n**Uptime**").unwrap();
    (states.into(), card.color.unwrap())
}

#[test]
fn status_names_a_mute_a_stop_and_a_missing_guild_until_each_ends() {
    let connected = (
        "**Hypixel** · connected\n**Discord** · connected".to_string(),
        GREEN,
    );
    let hypixel = |state: &str| {
        (
            format!("**Hypixel** · {state}\n**Discord** · connected"),
            RED,
        )
    };

    let (mut core, now) = working_core();
    let at = |seconds| now + Duration::from_secs(seconds);
    assert_eq!(status(&mut core, 1, now), connected);
    core.handle(line(MUTED), at(1));
    assert_eq!(status(&mut core, 2, at(2)), hypixel("connected (muted)"));
    core.handle(line(ONLINE_LINE_BACK), at(301));
    assert_eq!(status(&mut core, 3, at(302)), connected);

    core.handle(line(LEFT), at(303));
    assert_eq!(
        status(&mut core, 4, at(304)),
        hypixel("connected (not in a guild)")
    );
    core.handle(line(ACCOUNT_JOINED), at(305));
    read_ranks(&mut core, at(306));
    assert_eq!(status(&mut core, 5, at(307)), connected);

    closed(&mut core, BANNED, at(400));
    assert_eq!(
        status(&mut core, 6, at(401)),
        hypixel("disconnected (stopped reconnecting)")
    );
    reconnect(&mut core, at(402));
    assert_eq!(status(&mut core, 7, at(403)), hypixel("disconnected"));
    core.handle(Event::Connected(Side::Minecraft), at(404));
    assert_eq!(status(&mut core, 8, at(405)), connected);
}

// The game cannot get the answer in these states, so the guild channel shows it. Without a
// connection, it shows once the send queue gives up the line.
#[test]
fn the_line_of_status_names_a_mute_a_stop_and_a_missing_guild() {
    let rows = [
        (vec![line(MUTED)], "connected (muted)"),
        (vec![line(LEFT)], "connected (not in a guild)"),
        (
            vec![
                Event::Closed(BANNED.into()),
                Event::Disconnected(Side::Minecraft),
            ],
            "disconnected (stopped reconnecting)",
        ),
    ];
    for (events, state) in rows {
        let (mut core, now) = working_core();
        for event in events {
            core.handle(event, now);
        }
        let mut actions = core.handle(discord("Alice", "!status"), now);
        for second in 1..=20 {
            actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
        }
        let shown = format!("Hypixel {state}, Discord connected, up 5s, version ");
        let posted = actions.iter().any(|action| {
            matches!(action, Action::PostChat(ChatPost { lines: RelayedLines::Card(card), .. })
                if card.sections[1].starts_with(&shown))
        });
        assert!(posted, "{state}: {actions:?}");
    }
}

// The overview shows the setup checklist in this state, so only the card has the line.
#[test]
fn the_status_card_says_that_the_bridge_account_is_in_no_guild() {
    let (mut core, now) = ranked_core_with((settings().with_log_channel(None), ranked_kept()));
    core.handle(line(LEFT), now);
    open(&mut core, now);
    let actions = core.handle(panel_press("set:discord.log_channel", &["555"], "b1"), now);
    let card = actions.iter().find_map(|action| match action {
        Action::Alert {
            kind: AlertKind::BridgeStatus,
            card,
            ..
        } => Some((card.sections.join("\n"), card.color)),
        _ => None,
    });
    let shown = "**Bridge status**\n\
        -# 🟢 Connected to Hypixel as TIDEWATERRRRRRRR\n\
        🔴 Guild chat is off: not in a guild";
    assert_eq!(card, Some((shown.into(), Some(YELLOW))));
}

// The next login can be another account.
#[test]
fn a_logout_takes_the_mute_off_the_overview() {
    let (mut core, now) = working_core();
    core.handle(line(MUTED), now);
    let attention = "**The bridge account is muted,**";
    let muted = top(&open(&mut core, now));
    assert!(muted.contains(attention), "{muted}");
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("TIDEWATERRRRRRRR"), now);
    let logged_out = top(&open(&mut core, now));
    assert!(
        logged_out.contains("Log in with the bridge account") && !logged_out.contains(attention),
        "{logged_out}"
    );
    core.handle(account_login("Bridgy"), now);
    core.handle(Event::Connected(Side::Minecraft), now);
    let next = top(&open(&mut core, now));
    assert!(
        next.contains("Connected to Hypixel as Bridgy") && !next.contains("muted"),
        "{next}"
    );
}

// The bridge keeps the old guild's name for /leave, but the next account is not in that guild.
#[test]
fn a_logout_outside_a_guild_does_not_bring_the_old_guild_back() {
    let (mut core, now) = working_core();
    core.handle(line(LEFT), now);
    core.handle(admin_slash("logout", "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(submit("TIDEWATERRRRRRRR"), now);
    let logged_out = top(&open(&mut core, now));
    core.handle(account_login("Bridgy"), now);
    core.handle(Event::Connected(Side::Minecraft), now);
    let next = top(&open(&mut core, now));
    for shown in [logged_out, next] {
        assert!(!shown.contains("Quiet Harbor Lanterns"), "{shown}");
    }
}
