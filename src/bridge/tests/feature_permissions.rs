use super::panel::{member_press, panel_of, panel_press, text};
use super::player_links::id;
use super::waitlist::{EMPTY, SIGN_UP_CHANNEL, sign_up};
use super::*;

// What the adapter sends after a change on the Discord server.
pub(super) fn channels(access: &[(u64, bool)]) -> Event {
    bot_access(BotAccess {
        manage_roles: true,
        manage_nicknames: true,
        channels: access
            .iter()
            .map(|&(channel, can)| (id(channel), can))
            .collect(),
        ..BotAccess::default()
    })
}

pub(super) fn page(core: &mut Core, area: &str, now: Instant) -> String {
    let opened = core.handle(
        member_press(&format!("open:{area}"), &[], &[ADMIN_ROLE], false, "t9"),
        now,
    );
    let shown = text(panel_of(&opened));
    assert!(
        area == "overview" || !shown.starts_with("## Hybridge settings"),
        "open:{area} showed the overview: {shown}"
    );
    shown
}

#[test]
fn a_waitlist_channel_without_access_shows_disabled_and_opens_once_the_bot_can_post() {
    let (mut core, now) = ready_core();
    core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
    core.handle(
        member_press("open:joining", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let channel = SIGN_UP_CHANNEL.to_string();
    let actions = core.handle(
        panel_press("set:joining.waitlist_channel", &[&channel], "b1"),
        now,
    );
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Post { .. })),
        "{actions:?}"
    );
    assert!(
        text(panel_of(&actions))
            .contains("> ⚠️ **Waitlist is off** until the bot can view and post in <#50>."),
        "{actions:?}"
    );
    let granted = untagged(core.handle(channels(&[(SIGN_UP_CHANNEL, true)]), now));
    assert!(
        granted.contains(&untagged_post(Post::Card {
            channel: id(SIGN_UP_CHANNEL),
            card: sign_up(EMPTY, "Nobody is waiting."),
        })),
        "{granted:?}"
    );
    assert!(!page(&mut core, "joining", now).contains("is off**"));
}

#[test]
fn a_page_with_a_disabled_feature_turns_yellow() {
    let (mut core, now) =
        ready_core_with(settings().with_waitlist_channel(Some(id(SIGN_UP_CHANNEL))));
    core.handle(channels(&[(SIGN_UP_CHANNEL, false)]), now);
    let open = |core: &mut Core, area: &str| {
        let opened = core.handle(
            member_press(&format!("open:{area}"), &[], &[ADMIN_ROLE], false, "t9"),
            now,
        );
        panel_of(&opened).clone()
    };
    let joining = open(&mut core, "joining");
    assert!(
        text(&joining)
            .contains("> ⚠️ **Waitlist is off** until the bot can view and post in <#50>."),
        "{joining:?}"
    );
    assert_eq!(joining.color, YELLOW);
    assert_eq!(open(&mut core, "messages").color, BLURPLE);
}

#[test]
fn a_guild_channel_without_access_relays_nothing_until_the_bot_can_post() {
    let (mut core, now) = ranked_core_with((settings(), ranked_kept()));
    core.handle(channels(&[(GUILD_CHANNEL.get(), false)]), now);
    let hi = || line("Guild > Steve [Member]: hi");
    assert_eq!(relay(&mut core, hi()), []);
    let overview = page(&mut core, "overview", now);
    assert!(overview.contains("⬜ Guild channel <#42>\n"), "{overview}");
    assert!(
        overview.contains(
            "↳ ⚠️ **The guild channel is off** until the bot can view and post in <#42>."
        ),
        "{overview}"
    );
    core.handle(channels(&[(GUILD_CHANNEL.get(), true)]), now);
    assert_ne!(relay(&mut core, hi()), []);
}

#[test]
fn a_log_channel_without_access_gets_nothing_and_gets_the_status_card_once_the_bot_can_post() {
    let (mut core, now) = ready_core();
    core.handle(channels(&[(LOG_CHANNEL.get(), false)]), now);
    let problem = core.handle(
        Event::Problem("Hypixel kicked the bridge account.".into()),
        now,
    );
    let Action::Alert { card, .. } = alert(
        AlertKind::Problem,
        "Hypixel kicked the bridge account.",
        RED,
    ) else {
        unreachable!("an alert");
    };
    assert_eq!(
        problem,
        [Action::Alert {
            tag: None,
            channel: None,
            kind: AlertKind::Problem,
            role: None,
            card
        }]
    );
    let granted = core.handle(channels(&[(LOG_CHANNEL.get(), true)]), now);
    assert!(
        granted.iter().any(|action| matches!(
            action,
            Action::Alert { channel: Some(LOG_CHANNEL), card, .. } if card.sections[0].starts_with("**Bridge status**\n")
        )),
        "{granted:?}"
    );
    let again = core.handle(channels(&[(LOG_CHANNEL.get(), true)]), now);
    assert_eq!(again, []);
}
