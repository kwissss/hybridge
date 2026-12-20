use super::bans::{ban, banned_kick_audit, core_with_ban, steve};
use super::join_requests::{JOINED, NOT_BANNED, NOT_LINKED, REQUEST, request_post};
use super::moderation::KICKED;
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
            request_post("Steve", &[NOT_LINKED, "🚫 Banned: griefing"], "", false),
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
        [known(
            request_post("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
            STEVE
        )]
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
            Action::SendInGame("g kick Steve griefing".into()),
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
