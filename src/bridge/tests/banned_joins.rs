use super::bans::{ban, banned_kick_audit, core_with_ban, steve, steve_a_member};
use super::join_requests::{JOINED, NOT_LINKED, REQUEST, request_post};
use super::members_page::{feed, officer_opens};
use super::moderation::{KICKED, officer_slash};
use super::*;

#[test]
fn a_banned_players_join_request_comes_without_an_accept_button() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    assert_eq!(
        untagged(without_saves(core.handle(steve(), now))),
        [known(
            request_post(
                "Steve",
                &["🚫 **Banned** · griefing", NOT_LINKED],
                "",
                false
            ),
            STEVE
        )]
    );
    // Another player's ban changes nothing for Steve.
    let (mut core, now) = core_with_ban(Ban {
        uuid: POLARBLUNK,
        ..ban("griefing", None)
    });
    core.handle(line(REQUEST), now);
    assert_eq!(
        untagged(without_saves(core.handle(steve(), now))),
        [known(request_post("Steve", &[NOT_LINKED], "", true), STEVE)]
    );
}

#[test]
fn a_banned_player_who_joins_anyway_is_kicked_with_an_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    let actions = core.handle(line(JOINED), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    assert_eq!(
        without_saves(core.handle(steve(), now)),
        [
            steve_joined(),
            alert(
                AlertKind::BannedJoinKicked,
                "Steve joined the guild but is banned, so Hybridge kicks them. Reason: griefing",
                RED
            ),
            Action::LogPlayer(PlayerLog::JoinedGuild(player_logs::steve())),
            Action::SendInGame(format!("g kick {STEVE} griefing")),
        ]
    );
}

#[test]
fn the_kick_of_a_banned_player_who_joins_waits_for_its_answer_and_is_audited() {
    let cases = [
        ("kicked", Some(KICKED), banned_kick_audit(KICKED, GREEN, 2)),
        (
            "no answer",
            None,
            banned_kick_audit("Hypixel did not answer.", YELLOW, 12),
        ),
    ];
    for (label, reply, expected) in cases {
        let (mut core, now) = core_with_ban(ban("griefing", None));
        core.handle(line(JOINED), now);
        core.handle(steve(), now);
        let actions = match reply {
            Some(reply) => core.handle(line(reply), now),
            None => core.handle(Event::Tick, now + Duration::from_secs(10)),
        };
        assert!(actions.contains(&expected), "{label}: {actions:?}");
    }
}

#[test]
fn after_a_kick_refused_for_its_permission_a_banned_player_who_joins_only_alerts() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    feed_online_list(&mut core, now);
    all_permissions(&mut core, now);
    core.handle(line(JOINED), now);
    core.handle(steve(), now);
    let kicked = guild_info_answered(&mut core, now);
    core.handle(Event::Tick, kicked);
    // From Hypixel's rejections of a guild command, not captured.
    let refusal = "You do not have permission to kick people from the guild!";
    assert_eq!(
        core.handle(line(refusal), kicked),
        [banned_kick_audit(refusal, RED, 4)]
    );
    let later = now + Duration::from_secs(60);
    assert_eq!(
        without_saves(core.handle(line(JOINED), later)),
        [
            alert(
                AlertKind::BannedJoinNotKicked,
                "Steve joined the guild but is banned. Hybridge can't kick them until the bridge account's rank has the Kick Members permission. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it.",
                RED
            ),
            steve_joined(),
            Action::LogPlayer(PlayerLog::JoinedGuild(player_logs::steve())),
        ]
    );
    let opened = core.handle(
        super::panel::member_press("open:bans", &[], &[ADMIN_ROLE], false, "t1"),
        later,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(
        page.contains(
            "> ⚠️ **Kicking banned players is off** until the bridge account's rank has Kick Members. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it."
        ),
        "{page}"
    );
}

// Officers can invite a banned player while the bridge is offline, so the first member list
// after a start checks each listed member as a join would.
#[test]
fn a_banned_player_in_the_first_member_list_is_kicked_with_an_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    let actions = feed(&mut core, steve_a_member(), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let kicked = [
        alert(
            AlertKind::BannedJoinKicked,
            "Steve is in the guild but is banned, so Hybridge kicks them. Reason: griefing",
            RED,
        ),
        Action::SendInGame(format!("g kick {STEVE} griefing")),
    ];
    let mut actions = core.handle(steve(), now);
    actions.extend(sends_over_time(&mut core, Vec::new(), now));
    assert!(
        kicked.iter().all(|action| actions.contains(action)),
        "{actions:?}"
    );
    // The next list shows Steve again before the kick's notification, and kicks nobody twice.
    let later = now + Duration::from_secs(120);
    let opened = officer_opens(&mut core, later);
    let sent = sends_over_time(&mut core, opened, later);
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let actions = feed(&mut core, steve_a_member(), later + Duration::from_secs(6));
    assert!(
        !actions.iter().any(|action| kicked.contains(action)),
        "{actions:?}"
    );
}

#[test]
fn a_banned_player_whom_the_directory_knows_is_kicked_at_the_first_member_list() {
    let (mut core, now) = ready_core_with((
        settings().with_lookups(false),
        Kept {
            bans: vec![ban("griefing", None)],
            player_names: super::player_links::directory_knows(&["Steve"]),
            ..Kept::default()
        },
    ));
    let mut actions = feed(&mut core, steve_a_member(), now);
    actions.extend(sends_over_time(&mut core, Vec::new(), now));
    assert!(
        actions.contains(&alert(
            AlertKind::BannedJoinKicked,
            "Steve is in the guild but is banned, so Hybridge kicks them. Reason: griefing",
            RED,
        )) && actions.contains(&Action::SendInGame(format!("g kick {STEVE} griefing"))),
        "{actions:?}"
    );
}

// An admin added the word of the stored ban's reason to the filtered words after the ban.
fn core_with_ban_grown_by_the_filter() -> (Core, Instant, String) {
    let reason = ["x"; 50].join(" ");
    let (mut core, now) = connected_core_with((
        settings()
            .with_lookups(false)
            .with_filtered_words(vec!["x".into()]),
        Kept {
            bans: vec![ban(&reason, None)],
            ..Kept::default()
        },
    ));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    (core, now, reason)
}

// Hypixel closes the connection for a line over 255 bytes. This one has 40 bytes before the
// reason, 19 times 11 bytes, 3 bytes, and 3 bytes for the "…".
fn cut_kick() -> Action {
    let words = "[censored] ".repeat(19);
    Action::SendInGame(format!("g kick {STEVE} {words}[ce…"))
}

#[test]
fn the_kick_of_a_banned_player_who_joins_is_cut_to_one_line_when_the_filter_grows_its_reason() {
    let (mut core, now, reason) = core_with_ban_grown_by_the_filter();
    core.handle(line(JOINED), now);
    assert_eq!(
        without_saves(core.handle(steve(), now)),
        [
            steve_joined(),
            alert(
                AlertKind::BannedJoinKicked,
                &format!(
                    "Steve joined the guild but is banned, so Hybridge kicks them. Reason: {reason}"
                ),
                RED
            ),
            Action::LogPlayer(PlayerLog::JoinedGuild(player_logs::steve())),
            cut_kick(),
        ]
    );
    let audited = format!("Banned: {reason}");
    let facts = [("Player", "Steve"), ("Reason", audited.as_str())];
    let audit = entry_at("Member kicked", KICKED, GREEN, Some(STEVE), &facts, 2);
    let actions = core.handle(line(KICKED), now);
    assert!(actions.contains(&audit), "{actions:?}");
}

#[test]
fn the_kick_of_a_banned_player_in_a_member_list_is_cut_to_one_line_when_the_filter_grows_its_reason()
 {
    let (mut core, now, reason) = core_with_ban_grown_by_the_filter();
    let mut actions = feed(&mut core, steve_a_member(), now);
    actions.extend(core.handle(steve(), now));
    actions.extend(sends_over_time(&mut core, Vec::new(), now));
    let alerted = alert(
        AlertKind::BannedJoinKicked,
        &format!("Steve is in the guild but is banned, so Hybridge kicks them. Reason: {reason}"),
        RED,
    );
    assert!(
        actions.contains(&alerted) && actions.contains(&cut_kick()),
        "{actions:?}"
    );
}

fn saved_bans(actions: &[Action]) -> Vec<Ban> {
    let saved = actions.iter().rev().find_map(|action| match action {
        Action::Save(Part::Bans(bans)) => Some(bans.clone()),
        _ => None,
    });
    saved.expect("the bans are saved")
}

// Steve's list after a restart, with what it sends.
fn restart_lists_steve(bans: Vec<Ban>) -> Vec<Action> {
    let (mut core, now) = core_with_ban(bans[0].clone());
    let mut actions = feed(&mut core, steve_a_member(), now);
    actions.extend(core.handle(steve(), now));
    actions.extend(sends_over_time(&mut core, Vec::new(), now));
    actions
}

// The ban asked the officer whether to kick Steve, who was in the guild, and nobody kicked him.
// That choice holds across a restart until Steve leaves the guild.
#[test]
fn a_banned_member_left_to_the_officer_is_not_kicked_after_a_restart() {
    let (mut core, now) = ready_core_with(Kept {
        role_permissions: ranked_kept().role_permissions,
        ..Kept::default()
    });
    core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now);
    core.handle(steve(), now);
    let banned = feed(&mut core, steve_a_member(), now);
    let kicked = Action::SendInGame(format!("g kick {STEVE} griefing"));
    let actions = restart_lists_steve(saved_bans(&banned));
    assert!(
        !actions.contains(&kicked)
            && !actions
                .iter()
                .any(|action| matches!(action, Action::Alert { .. })),
        "{actions:?}"
    );
    let mut left = core.handle(line("[VIP] Steve left the guild!"), now);
    left.extend(core.handle(steve(), now));
    let actions = restart_lists_steve(saved_bans(&left));
    assert!(actions.contains(&kicked), "{actions:?}");
}
