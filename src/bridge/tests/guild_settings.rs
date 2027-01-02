use super::moderation::{officer_slash, slash_interaction};
use super::*;

#[test]
fn slow_chat_runs_as_a_guild_command() {
    let (mut core, now) = ready_core();
    let actions = core.handle(officer_slash("slow", &[], "t1"), now);
    assert_eq!(sends(actions), [Action::SendInGame("g slow".into())]);
}

#[test]
fn slow_chat_answers_and_names_the_officer_in_the_notice() {
    // Captured from Hypixel.
    let cases = [
        (
            "Guild > [VIP+] TIDEWATERRRRRRRR enabled the chat throttle! You can only send messages every 10 seconds",
            "Alice (Discord) turned on slow chat: one message every **10 seconds**",
            RED,
        ),
        (
            "Guild > [VIP+] TIDEWATERRRRRRRR disabled the chat throttle!",
            "Alice (Discord) turned off slow chat",
            GREEN,
        ),
    ];
    for (reply, notice, color) in cases {
        let (mut core, now) = ready_core();
        core.handle(officer_slash("slow", &[], "t1"), now);
        let actions = core.handle(line(reply), now);
        assert_eq!(
            actions[0],
            Action::EditResponse {
                interaction: slash_interaction("t1"),
                card: answer(
                    "Slow Chat",
                    reply.strip_prefix("Guild > ").unwrap_or(reply),
                    GREEN
                )
            },
            "{reply}"
        );
        assert_eq!(
            actions.last(),
            Some(&card_to(
                GUILD_CHANNEL,
                guild_notifications::notification_text(notice, color)
            )),
            "{reply}"
        );
    }
}
