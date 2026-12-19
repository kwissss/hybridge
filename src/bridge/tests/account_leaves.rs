use super::account_joins::MC_GREEN;
use super::own_permissions::all_permissions;
use super::*;

const ONLINE_LINE_BACK: &str = "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online.";

// Reported, not captured: what Hypixel shows the bridge account after /g leave.
pub(super) const LEFT: &str = "You left the guild!";

// Captured on 2026-12-19, with a made-up name: what Hypixel shows the bridge account when an
// officer kicks it with a reason. It came between two dashed lines.
pub(super) const KICKED: &str =
    "You were kicked from the guild by [VIP] Alice for reason 'stinky?'.";

const MC_YELLOW: u32 = 0xFFFF55;

// The captured line in its captured colors: yellow, the kicker green, then yellow again.
fn kicked() -> Event {
    Event::ChatLine(ChatText {
        text: KICKED.into(),
        colors: vec![(0, MC_YELLOW), (34, MC_GREEN), (46, MC_YELLOW)],
    })
}

// Captured on 2026-12-19: what Hypixel shows the Guild Master after /g disband and /g confirm.
pub(super) const DISBANDED: &str = "[VIP+] KRISTIAAAAAAAAAN disbanded the guild.";

// The online line came back, so the bridge knows that the account is in a guild.
fn in_guild_core() -> (Core, Instant) {
    let (mut core, now) = ready_core();
    core.handle(line(ONLINE_LINE_BACK), now);
    all_permissions(&mut core, now);
    (core, now + Duration::from_secs(1))
}

fn outside_alert(reply: &str) -> Action {
    alert(
        &format!(
            "The bridge account isn't in a guild, so Discord messages don't reach the game. Invite KRISTIAAAAAAAAAN to your guild in the game, or run /join <guild>. Hypixel says: {reply}"
        ),
        RED,
    )
}

#[test]
fn the_accounts_own_leave_or_kick_puts_it_outside_a_guild_at_once() {
    for (event, reply) in [
        (line(LEFT), LEFT),
        (
            line(DISBANDED),
            "\\[VIP+] KRISTIAAAAAAAAAN disbanded the guild.",
        ),
        (
            kicked(),
            "You were kicked from the guild by \\[VIP] Alice for reason 'stinky?'.",
        ),
        (
            line("You were kicked from the guild by [MVP+] Steve_K for reason 'spam'."),
            "You were kicked from the guild by \\[MVP+] Steve\\_K for reason 'spam'.",
        ),
        (
            line("You were kicked from the guild by Alice for reason 'rule 1: no spam'."),
            "You were kicked from the guild by Alice for reason 'rule 1: no spam'.",
        ),
    ] {
        let (mut core, now) = in_guild_core();
        assert_eq!(
            core.handle(event, now),
            [
                outside_alert(reply),
                Action::SetAccountState(AccountState::OutsideGuild),
            ],
            "{reply}"
        );
    }
}

// An officer types the reason, so it must not ping or format anything in the alert.
#[test]
fn the_reason_of_the_accounts_own_kick_shows_as_typed_in_the_alert() {
    for (reason, shown) in [
        (
            "**bold** _it_ ~~gone~~ ||spoiler||",
            "\\*\\*bold\\*\\* \\_it\\_ \\~\\~gone\\~\\~ \\|\\|spoiler\\|\\|",
        ),
        ("`code` \\*", "\\`code\\` \\\\\\*"),
        (
            "<@123> <@&456> <#789> <t:1700000000:R>",
            "\\<\\@123> \\<\\@&456> \\<#789> \\<t:1700000000:R>",
        ),
        ("@everyone @here", "\\@everyone \\@here"),
        (
            "[click](https://example.com)",
            "\\[click](https://example.com)",
        ),
    ] {
        let (mut core, now) = in_guild_core();
        let kick = format!("You were kicked from the guild by Alice for reason '{reason}'.");
        assert_eq!(
            core.handle(line(&kick), now)[0],
            outside_alert(&format!(
                "You were kicked from the guild by Alice for reason '{shown}'."
            )),
            "{reason}"
        );
    }
}

#[test]
fn chat_with_the_words_of_a_leave_or_kick_keeps_the_account_in_its_guild() {
    let (mut core, now) = in_guild_core();
    for text in [
        "Guild > [VIP] Steve: You left the guild!",
        "Officer > Steve [Officer]: You were kicked from the guild by Alice",
        "From [MVP+] Steve: You left the guild!",
        "Guild > [VIP] Steve: Steve disbanded the guild.",
    ] {
        let actions = core.handle(line(text), now);
        assert!(
            !actions
                .iter()
                .any(|action| matches!(action, Action::Alert { .. } | Action::SetAccountState(_))),
            "{text}: {actions:?}"
        );
    }
    assert!(core.handle(line(LEFT), now).contains(&outside_alert(LEFT)));
}

// From research of Hypixel's guild invitation, not captured.
const INVITATION: &str = "-----------------------------------------------------\n[MVP++] Steve has invited you to join their guild, MyGuild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";

// An account in a guild ignores invitations.
#[test]
fn after_its_own_kick_the_account_asks_admins_about_an_invitation() {
    let (mut core, now) = in_guild_core();
    core.handle(line(KICKED), now);
    let actions = core.handle(line(INVITATION), now);
    assert!(
        matches!(actions.as_slice(), [Action::Alert { card, .. }] if card.buttons.len() == 1),
        "{actions:?}"
    );
}

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.
const JOINED: &str = "[VIP+] KRISTIAAAAAAAAAN joined the guild!";

// A kick before the account spoke in its new guild still ends that join.
#[test]
fn a_join_after_a_kick_reads_the_member_list_again() {
    let (mut core, now) = ready_core();
    core.handle(line("You must be in a guild to use this command!"), now);
    let joined = core.handle(line(JOINED), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(10);
    core.handle(line(KICKED), later);
    feed_online_list(&mut core, later);
    let again = core.handle(line(JOINED), later);
    assert_eq!(
        sends_over_time(&mut core, again, later),
        [Action::SendInGame("g members".into()), online_line()]
    );
}

#[test]
fn the_accounts_own_kick_during_a_query_still_puts_it_outside_a_guild() {
    let (mut core, now) = in_guild_core();
    let asked = core.handle(slash("list", 9, "t0"), now);
    assert!(asked.contains(&Action::SendInGame("g members".into())));
    let framed = format!(
        "-----------------------------------------------------\n{KICKED}\n-----------------------------------------------------"
    );
    assert!(
        core.handle(line(&framed), now)
            .contains(&Action::SetAccountState(AccountState::OutsideGuild))
    );
}
