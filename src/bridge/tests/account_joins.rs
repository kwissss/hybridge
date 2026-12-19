use super::auto_rank_runs::on;
use super::auto_ranks::rule;
use super::*;

const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

// Shaped like a join notification captured on 2026-12-19, with the bridge account as the
// player.
pub(super) const JOINED: &str = "[VIP+] KRISTIAAAAAAAAAN joined the guild!";

// Hypixel refused the login's member list, so the bridge knows that the account is in no guild.
// A rule asks for a SkyBlock level, which a new member's join would fetch.
fn outside_core() -> (Core, Instant) {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now) = ready_core_with(on(rules));
    core.handle(line(OUTSIDE_GUILD), now);
    (core, now)
}

#[test]
fn the_accounts_own_join_posts_no_join_card_keeps_no_join_date_and_fetches_no_level() {
    let (mut core, now) = outside_core();
    let actions = core.handle(line(JOINED), now);
    let unwanted: Vec<&Action> = actions
        .iter()
        .filter(|action| {
            matches!(
                action,
                Action::PostCard { .. } | Action::Post { .. } | Action::Save(_) | Action::Fetch(_)
            )
        })
        .collect();
    assert_eq!(unwanted, Vec::<&Action>::new());
}

// Ranks, the guild's name, and the roles come from the member list.
#[test]
fn the_accounts_own_join_reads_the_member_list_at_once() {
    let (mut core, now) = outside_core();
    let actions = core.handle(line(JOINED), now);
    assert!(
        sends_over_time(&mut core, actions, now).contains(&Action::SendInGame("g members".into()))
    );
}

// From research of Hypixel's guild invitation, not captured.
const INVITATION: &str = "-----------------------------------------------------\n[MVP++] Steve has invited you to join their guild, MyGuild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";

// The member list goes ahead of the online line, so the bridge knows the guild's name before the
// account speaks there.
#[test]
fn an_accepted_invitation_reads_the_member_list_before_the_online_line() {
    let (mut core, now) = ready_core();
    core.handle(line(OUTSIDE_GUILD), now);
    let invited = core.handle(line(INVITATION), now);
    assert_eq!(
        sends(invited),
        [Action::SendInGame("g accept Steve".into())]
    );
    let joined = core.handle(line(JOINED), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [Action::SendInGame("g members".into()), online_line()]
    );
}

// Discord messages wait while the account cannot speak, so the online line goes at once
// instead of after the 5 minutes between speak checks.
#[test]
fn the_accounts_own_join_checks_at_once_that_it_can_speak() {
    let (mut core, now) = outside_core();
    let joined = core.handle(line(JOINED), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [Action::SendInGame("g members".into()), online_line()]
    );
}

// A Discord message that waits in the queue goes after the online line, which shows at once
// whether the account can speak in the new guild.
#[test]
fn the_accounts_own_join_checks_that_it_can_speak_ahead_of_waiting_messages() {
    let (mut core, now) = ready_core();
    core.handle(discord("Alice", "hi"), now);
    core.handle(discord("Alice", "there"), now);
    let joined = core.handle(line(JOINED), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [
            Action::SendInGame("g members".into()),
            online_line(),
            Action::SendInGame("gc Alice: there".into()),
        ]
    );
}

const ONLINE_LINE_BACK: &str = "Guild > [VIP+] KRISTIAAAAAAAAAN [GM]: The bridge is online.";

// The account joined, and the member list showed it in the guild. The actions are those of the
// member list.
fn joined_and_listed(core: &mut Core, now: Instant) -> Vec<Action> {
    let joined = core.handle(line(JOINED), now);
    sends_over_time(core, joined, now);
    feed_online_list(core, now + Duration::from_secs(5))
}

fn joined_alert(text: &str) -> Action {
    alert(text, GREEN)
}

#[test]
fn the_first_join_tells_admins_that_discord_messages_reach_the_game() {
    let (mut core, now) = outside_core();
    let listed = joined_and_listed(&mut core, now);
    let alerts: Vec<Action> = listed
        .into_iter()
        .filter(|action| matches!(action, Action::Alert { .. }))
        .collect();
    assert_eq!(
        alerts,
        [joined_alert(
            "The bridge account joined TEST Guild Pls Ignore. Discord messages reach the game now."
        )]
    );
}

// After a restart the bridge does not know yet that the account is in no guild.
#[test]
fn a_join_right_after_a_restart_tells_admins_too() {
    let (mut core, now) = ready_core();
    core.handle(line(INVITATION), now);
    let listed = joined_and_listed(&mut core, now);
    assert!(
        listed.contains(&joined_alert(
            "The bridge account joined TEST Guild Pls Ignore. Discord messages reach the game now."
        )),
        "{listed:?}"
    );
}

// The online line coming back shows that the account can speak, not that it joined.
#[test]
fn the_join_alert_waits_for_the_member_list() {
    let (mut core, now) = outside_core();
    let joined = core.handle(line(JOINED), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(5);
    assert_eq!(core.handle(line(ONLINE_LINE_BACK), later), []);
    assert!(feed_online_list(&mut core, later).contains(&joined_alert(
        "The bridge account joined TEST Guild Pls Ignore. Discord messages reach the game now."
    )));
}

// An account that was already in a guild at the first start joined nothing.
#[test]
fn an_account_already_in_a_guild_at_the_start_gets_no_join_alert() {
    let (mut core, now) = ready_core();
    let listed = feed_online_list(&mut core, now);
    assert_eq!(
        without_sends(without_saves(listed)),
        [Action::SetAccountState(AccountState::Speaking)]
    );
}

pub(super) const MC_GREEN: u32 = 0x55FF55;

const MC_GOLD: u32 = 0xFFAA00;

// Captured on 2026-12-19, with a made-up guild name: what Hypixel shows the joiner, raw
// `§aYou joined §6MyGuild§a!`.
pub(super) fn you_joined() -> Event {
    Event::ChatLine(ChatText {
        text: "You joined MyGuild!".into(),
        colors: vec![(0, MC_GREEN), (11, MC_GOLD), (18, MC_GREEN)],
    })
}

#[test]
fn the_joiners_own_line_is_the_accounts_own_join() {
    let (mut core, now) = outside_core();
    let joined = core.handle(you_joined(), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [Action::SendInGame("g members".into()), online_line()]
    );
}

// Hypixel shows the join to the guild too, in either order.
#[test]
fn both_join_lines_read_the_member_list_and_write_the_online_line_once() {
    for second_line_first in [false, true] {
        let (mut core, now) = outside_core();
        let mut sent = Vec::new();
        let mut lines = [you_joined(), line(JOINED)];
        if second_line_first {
            lines.reverse();
        }
        for (second, event) in (0..).zip(lines) {
            let at = now + Duration::from_secs(10 * second);
            let actions = core.handle(event, at);
            sent.extend(sends_over_time(&mut core, actions, at));
        }
        assert_eq!(
            sent,
            [Action::SendInGame("g members".into()), online_line()],
            "second line first: {second_line_first}"
        );
    }
}

// Both join lines come, in either order, and the member list of the new guild gives one alert.
#[test]
fn both_join_lines_give_one_join_alert_with_the_member_list() {
    for guild_line_first in [true, false] {
        let (mut core, now) = outside_core();
        let mut lines = [you_joined(), line(JOINED)];
        if !guild_line_first {
            lines.reverse();
        }
        for event in lines {
            core.handle(event, now);
        }
        let listed: Vec<Action> = ONLINE_LIST
            .iter()
            .map(|text| text.replace("TEST Guild Pls Ignore", "MyGuild"))
            .flat_map(|text| core.handle(line(&text), now))
            .filter(|action| matches!(action, Action::Alert { .. }))
            .collect();
        assert_eq!(
            listed,
            [joined_alert(
                "The bridge account joined MyGuild. Discord messages reach the game now."
            )],
            "guild line first: {guild_line_first}"
        );
    }
}

#[test]
fn the_joiners_words_without_hypixels_colors_join_nothing() {
    let (mut core, now) = outside_core();
    for text in [
        "You joined MyGuild!",
        "Guild > [VIP] Steve: You joined MyGuild!",
    ] {
        let actions = core.handle(line(text), now);
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{text}");
    }
    let joined = core.handle(you_joined(), now);
    assert_eq!(
        sends_over_time(&mut core, joined, now),
        [Action::SendInGame("g members".into()), online_line()]
    );
}
