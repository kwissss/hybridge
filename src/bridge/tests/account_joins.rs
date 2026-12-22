use super::auto_rank_runs::on;
use super::auto_ranks::rule;
use super::*;

const OUTSIDE_GUILD: &str = "You must be in a guild to use this command!";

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
    let actions = core.handle(line(ACCOUNT_JOINED), now);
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
    let actions = core.handle(line(ACCOUNT_JOINED), now);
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
    let joined = core.handle(line(ACCOUNT_JOINED), now);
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
    let joined = core.handle(line(ACCOUNT_JOINED), now);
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
    let at = |seconds| now + Duration::from_secs(seconds);
    core.handle(discord("Alice", "hi"), now);
    core.handle(discord("Alice", "there"), now);
    core.handle(echo("Alice: hi"), now);
    let mut sent = sends(core.handle(line(ACCOUNT_JOINED), now));
    let steps = [
        (Event::Tick, 1),
        (Event::Tick, 2),
        (echo("Bridge is online."), 2),
        (Event::Tick, 3),
    ];
    for (event, second) in steps {
        sent.extend(sends(core.handle(event, at(second))));
    }
    assert_eq!(
        sent,
        [
            Action::SendInGame("g members".into()),
            online_line(),
            Action::SendInGame("gc Alice: there".into()),
        ]
    );
}

// The account joined, and the member list showed it in the guild. The actions are those of the
// member list.
fn joined_and_listed(core: &mut Core, now: Instant) -> Vec<Action> {
    let joined = core.handle(line(ACCOUNT_JOINED), now);
    sends_over_time(core, joined, now);
    feed_online_list(core, now + Duration::from_secs(5))
}

fn joined_alert(text: &str) -> Action {
    alert(AlertKind::AccountJoined, text, GREEN)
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
            "The bridge account joined Quiet Harbor Lanterns. Discord messages reach the game now."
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
            "The bridge account joined Quiet Harbor Lanterns. Discord messages reach the game now."
        )),
        "{listed:?}"
    );
}

// The online line coming back shows that the account can speak, not that it joined.
#[test]
fn the_join_alert_waits_for_the_member_list() {
    let (mut core, now) = outside_core();
    let joined = core.handle(line(ACCOUNT_JOINED), now);
    sends_over_time(&mut core, joined, now);
    let later = now + Duration::from_secs(5);
    assert_eq!(core.handle(line(ONLINE_LINE_BACK), later), []);
    assert!(feed_online_list(&mut core, later).contains(&joined_alert(
        "The bridge account joined Quiet Harbor Lanterns. Discord messages reach the game now."
    )));
}

// An account that was already in a guild at the first start joined nothing.
#[test]
fn an_account_already_in_a_guild_at_the_start_gets_no_join_alert() {
    let (mut core, now) = ready_core_with(guild_data_read());
    let listed = feed_online_list(&mut core, now);
    assert_eq!(
        without_sends(without_saves(listed)),
        [Action::SetAccountState(AccountState::Speaking)]
    );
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
        let mut lines = [you_joined(), line(ACCOUNT_JOINED)];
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
        let mut lines = [you_joined(), line(ACCOUNT_JOINED)];
        if !guild_line_first {
            lines.reverse();
        }
        for event in lines {
            core.handle(event, now);
        }
        let listed: Vec<Action> = ONLINE_LIST
            .iter()
            .map(|text| text.replace("Quiet Harbor Lanterns", "MyGuild"))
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

// Captured on 2026-12-21: what Hypixel shows the bridge account after /g create, raw
// `§aYou created the §6TEST Guild Pls Ignore§a guild!`.
const CREATED: &str = "You created the TEST Guild Pls Ignore guild!";

const CREATED_COLORS: [(usize, u32); 3] = [(0, MC_GREEN), (16, MC_GOLD), (37, MC_GREEN)];

fn created(colors: &[(usize, u32)]) -> Event {
    Event::ChatLine(ChatText {
        text: CREATED.into(),
        colors: colors.to_vec(),
    })
}

#[test]
fn the_guild_that_the_account_creates_is_its_own_join() {
    let joined = vec![Action::SendInGame("g members".into()), online_line()];
    let cases = [
        (
            "captured: created with Hypixel's colors",
            created(&CREATED_COLORS),
            joined,
        ),
        ("the same words without colors", line(CREATED), vec![]),
        (
            "the same words all in green",
            created(&[(0, MC_GREEN)]),
            vec![],
        ),
        (
            "the guild's name in green",
            created(&[(0, MC_GREEN), (16, MC_GREEN), (37, MC_GREEN)]),
            vec![],
        ),
        (
            "a player's guild chat line",
            line("Guild > [VIP] Steve: You created the TEST Guild Pls Ignore guild!"),
            vec![],
        ),
    ];
    for (label, event, expected) in cases {
        let (mut core, now) = outside_core();
        let actions = core.handle(event, now);
        assert_eq!(
            sends_over_time(&mut core, actions, now),
            expected,
            "{label}"
        );
    }
}

// The guild's name comes from the line, before any member list names it.
#[test]
fn the_created_guild_is_named_by_its_line() {
    let (mut core, now) = outside_core();
    core.handle(created(&CREATED_COLORS), now);
    let asked = core.handle(super::logout::admin_slash("leave", "t2"), now);
    let [
        Action::Respond {
            response: Response::PrivateCard(card),
            ..
        },
    ] = asked.as_slice()
    else {
        panic!("{asked:?}");
    };
    assert_eq!(
        card_text(card),
        "Leave **TEST Guild Pls Ignore**? Guild chat stops until the bridge account joins a guild again."
    );
}
