use super::*;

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
        sender: None,
    })
}

// Captured on 2026-12-19: what Hypixel shows the Guild Master after /g disband and /g confirm.
pub(super) const DISBANDED: &str = "[VIP+] TIDEWATERRRRRRRR disbanded the guild.";

// The member list showed the account in a guild.
fn in_guild_core() -> (Core, Instant) {
    settled_core()
}

fn outside_alert(reply: &str) -> Action {
    alert(
        AlertKind::OutsideGuild,
        &format!(
            "The bridge account isn't in a guild, so Discord messages don't reach the game. Invite TIDEWATERRRRRRRR to your guild in the game, or run /join <guild>. Hypixel says: {reply}"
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
            "[VIP+] TIDEWATERRRRRRRR disbanded the guild.",
        ),
        (
            kicked(),
            "You were kicked from the guild by [VIP] Alice for reason 'stinky?'.",
        ),
        (
            line("You were kicked from the guild by [MVP+] Steve_K for reason 'spam'."),
            "You were kicked from the guild by [MVP+] Steve\\_K for reason 'spam'.",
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
        // Each bracket before the end of the link takes an escape, because a link can hold brackets.
        ("[VIP] Steve [a](b)", "\\[VIP] Steve \\[a](b)"),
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
        matches!(actions.as_slice(), [Action::Alert { card, .. }, Action::Fetch(_)] if card.buttons.len() == 1),
        "{actions:?}"
    );
}

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.

// A kick before the account spoke in its new guild still ends that join.
#[test]
fn a_join_after_a_kick_reads_the_member_list_again() {
    let (mut core, now) = ready_core();
    core.handle(line("You must be in a guild to use this command!"), now);
    let joined = core.handle(line(ACCOUNT_JOINED), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(10);
    core.handle(line(KICKED), later);
    feed_online_list(&mut core, later);
    let again = core.handle(line(ACCOUNT_JOINED), later);
    assert_eq!(
        sends_over_time(&mut core, again, later),
        [Action::SendInGame("g members".into()), online_line()]
    );
}

#[test]
fn the_accounts_own_kick_during_a_query_still_puts_it_outside_a_guild() {
    let (mut core, now) = in_guild_core();
    let asked = core.handle(slash("guildinfo", 7, "t1"), now);
    assert!(asked.contains(&Action::SendInGame("g info".into())));
    let between_boundaries = format!(
        "-----------------------------------------------------\n{KICKED}\n-----------------------------------------------------"
    );
    assert!(
        core.handle(line(&between_boundaries), now)
            .contains(&Action::SetAccountState(AccountState::OutsideGuild))
    );
}

// An open Members page asks for the member list, and the kick comes before Hypixel's answer.
fn kicked_before_the_list() -> (Core, Instant) {
    let (mut core, settled) = in_guild_core();
    let now = settled + Duration::from_secs(60);
    let opened = super::members_page::officer_opens(&mut core, now);
    assert_eq!(sends(opened), [Action::SendInGame("g members".into())]);
    assert!(
        core.handle(line(KICKED), now)
            .contains(&Action::SetAccountState(AccountState::OutsideGuild))
    );
    (core, now)
}

fn alerts_and_states(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::Alert { .. } | Action::SetAccountState(_)))
        .collect()
}

#[test]
fn a_list_from_before_the_kick_keeps_the_account_outside_and_the_next_list_goes_out_in_5_minutes() {
    let (mut core, now) = kicked_before_the_list();
    let listed = feed_online_list(&mut core, now);
    assert_eq!(alerts_and_states(&listed), Vec::<&Action>::new());
    let mut sent = Vec::new();
    for second in 1..=300 {
        let at = now + Duration::from_secs(second);
        let ticked = sends(core.handle(Event::Tick, at));
        sent.extend(ticked.into_iter().map(|line| (second, line)));
    }
    assert_eq!(sent, [(300, Action::SendInGame("g members".into()))]);
}

#[test]
fn after_a_list_from_before_the_kick_the_first_list_of_the_new_guild_gives_the_join_alert() {
    for joins_before_the_old_list in [false, true] {
        let (mut core, now) = kicked_before_the_list();
        let mut actions = Vec::new();
        if joins_before_the_old_list {
            actions.extend(core.handle(line(ACCOUNT_JOINED), now));
            actions.extend(feed_online_list(&mut core, now));
        } else {
            actions.extend(feed_online_list(&mut core, now));
            actions.extend(core.handle(line(ACCOUNT_JOINED), now));
        }
        assert_eq!(
            alerts_and_states(&actions),
            Vec::<&Action>::new(),
            "joins before the old list: {joins_before_the_old_list}"
        );
        let sent = sends_over_time(&mut core, actions, now);
        assert!(sent.contains(&Action::SendInGame("g members".into())));
        let later = now + Duration::from_secs(5);
        let listed: Vec<Action> = ONLINE_LIST
            .iter()
            .map(|text| text.replace("Quiet Harbor Lanterns", "MyGuild"))
            .flat_map(|text| core.handle(line(&text), later))
            .collect();
        assert_eq!(
            alerts_and_states(&listed),
            [
                &alert(
                    AlertKind::AccountJoined,
                    "The bridge account joined MyGuild. Discord messages reach the game now.",
                    GREEN,
                ),
                &Action::SetAccountState(AccountState::Speaking),
            ],
            "joins before the old list: {joins_before_the_old_list}"
        );
    }
}
