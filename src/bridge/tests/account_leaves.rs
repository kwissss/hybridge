use super::own_permissions::all_permissions;
use super::*;

const ONLINE_LINE_BACK: &str = "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online.";

// Reported, not captured: what Hypixel shows the bridge account after /g leave.
pub(super) const LEFT: &str = "You left the guild!";

// Reported, not captured: what Hypixel shows a kicked player, here with the kicker's rank.
pub(super) const KICKED: &str = "You were kicked from the guild by [MVP+] Steve_K!";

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
    for (text, reply) in [
        (LEFT, LEFT),
        (DISBANDED, DISBANDED),
        (
            KICKED,
            "You were kicked from the guild by [MVP+] Steve\\_K!",
        ),
    ] {
        let (mut core, now) = in_guild_core();
        assert_eq!(
            core.handle(line(text), now),
            [
                outside_alert(reply),
                Action::SetAccountState(AccountState::OutsideGuild),
            ],
            "{text}"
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

// From research of Hypixel's join notification, not captured, with the bridge account as the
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
