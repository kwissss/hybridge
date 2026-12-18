use super::auto_links::STEVE;
use super::bans::{ban, steve};
use super::join_requests::JOINED;
use super::members_page::BRIDGE_ACCOUNT;
use super::moderation::{audit, deferred_privately, officer_slash, result};
use super::*;

// From research of Hypixel's replies to /g invite, not captured, because the test guild has no
// second account to invite.
const INVITED: &str = "You invited [VIP] Steve to your guild. They have 5 minutes to accept.";
const INVITED_OFFLINE: &str = "You sent an offline invite to [VIP] Steve! They will have 5 minutes to accept once they come online!";

// The player directory knows Steve and the bridge account, but neither has a last seen time.
fn named() -> Kept {
    Kept {
        player_names: [(STEVE, "Steve"), (BRIDGE_ACCOUNT, "KRISTIAAAAAAAAAN")]
            .into_iter()
            .map(|(uuid, name)| PlayerName {
                uuid: uuid.into(),
                name: name.into(),
                at: wall(0),
            })
            .collect(),
        ..Kept::default()
    }
}

fn invite(core: &mut Core, player: &str, now: Instant) -> Vec<Action> {
    core.handle(officer_slash("invite", &[player], "t1"), now)
}

fn the_join_card(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::PostCard { .. }))
        .collect()
}

#[test]
fn each_answer_to_an_invite_gets_a_clear_reply() {
    let cases = [
        (
            "research: online",
            "Steve",
            INVITED,
            "Invited Steve, who has 5m to accept.",
            GREEN,
        ),
        (
            "research: offline",
            "Steve",
            INVITED_OFFLINE,
            "Invited Steve, who is offline and has 5m to accept after they come online.",
            GREEN,
        ),
        (
            "research: in another guild",
            "Steve",
            "[VIP] Steve is already in another guild!",
            "Steve is in another guild and must leave it before they can join.",
            RED,
        ),
        (
            "captured: already in this guild",
            "KRISTIAAAAAAAAAN",
            "[VIP+] KRISTIAAAAAAAAAN is already in your guild!",
            "KRISTIAAAAAAAAAN is already in the guild.",
            RED,
        ),
        (
            "research: already invited",
            "Steve",
            "You've already invited [VIP] Steve to your guild! Wait for them to accept!",
            "Steve already has an invite. Wait for them to accept it.",
            RED,
        ),
        (
            "research: invites turned off",
            "Steve",
            "You cannot invite this player to your guild!",
            "Steve does not take guild invites. Ask them to allow guild invites in their Hypixel social settings.",
            RED,
        ),
        (
            "unknown player, in the captured form",
            "Steve",
            "Can't find a player by the name of 'Steve'",
            "No player is named Steve.",
            RED,
        ),
        (
            "research: full guild",
            "Steve",
            "Your guild is full!",
            "The guild is full. Make room before the next invite.",
            RED,
        ),
        (
            "research: no permission",
            "Steve",
            "You do not have permission to invite players!",
            "The bridge account's guild rank cannot invite players. Give the rank that permission in the game.",
            RED,
        ),
        (
            "research: no permission for guild commands",
            "Steve",
            "Your guild rank does not have permission to use this!",
            "The bridge account's guild rank cannot invite players. Give the rank that permission in the game.",
            RED,
        ),
        (
            "unknown answer",
            "Steve",
            "You must be the Guild Master to use that command",
            "You must be the Guild Master to use that command",
            RED,
        ),
    ];
    for (label, player, answer, reply, color) in cases {
        let (mut core, now) = ready_core_with(named());
        assert_eq!(
            invite(&mut core, player, now),
            [
                deferred_privately("t1"),
                Action::SendInGame(format!("g invite {player}")),
            ],
            "{label}"
        );
        let command = format!("/invite {player}");
        assert_eq!(
            core.handle(line(answer), now)[..2],
            [
                result("t1", "Invite", reply, color),
                audit("Invite", &command, reply, color),
            ],
            "{label}"
        );
    }
}

#[test]
fn inviting_a_member_or_a_banned_player_sends_nothing_and_says_why() {
    let member = seen_members(&[(STEVE, "Steve", 1_700_000_000)]);
    let banned_until = Kept {
        bans: vec![ban("griefing", Some(wall(3600)))],
        ..named()
    };
    let banned = Kept {
        bans: vec![ban("griefing", None)],
        ..named()
    };
    let cases = [
        ("member", member, "Steve is already in the guild."),
        (
            "ban with an end",
            banned_until,
            "Steve is banned until <t:1700003600:f>. Lift the ban with /unban to invite them. Reason: griefing",
        ),
        (
            "ban without an end",
            banned,
            "Steve is banned without an end. Lift the ban with /unban to invite them. Reason: griefing",
        ),
    ];
    for (label, kept, reply) in cases {
        let (mut core, now) = ready_core_with(kept);
        assert_eq!(
            without_saves(invite(&mut core, "steve", now)),
            [
                deferred_privately("t1"),
                result("t1", "Invite", reply, RED),
                audit("Invite", "/invite steve", reply, RED),
            ],
            "{label}"
        );
    }
}

#[test]
fn an_invite_waits_for_the_uuid_and_an_unknown_name_sends_nothing() {
    let (mut core, now) = ready_core();
    assert_eq!(
        invite(&mut core, "steve", now),
        [
            deferred_privately("t1"),
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
    assert_eq!(
        sends(core.handle(steve(), now)),
        [Action::SendInGame("g invite Steve".into())]
    );
    let (mut core, now) = ready_core();
    invite(&mut core, "NoSuchPlayer123", now);
    let unknown = include_str!("fixtures/mojang_unknown.json");
    let fetch = Fetch::UuidOfName("nosuchplayer123".into());
    let reply = "No player is named NoSuchPlayer123.";
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [
            result("t1", "Invite", reply, RED),
            audit("Invite", "/invite NoSuchPlayer123", reply, RED),
        ]
    );
}

#[test]
fn a_join_after_an_invite_from_the_bridge_names_the_officer() {
    let credited = known(
        Action::PostCard {
            channel: GUILD_CHANNEL,
            card: Card {
                color: GREEN,
                head: Some("Steve".into()),
                head_uuid: None,
                sections: vec![
                    "### 👋 [VIP] Steve joined the guild!".into(),
                    "Invited by Alice (Discord)".into(),
                ],
                buttons: Vec::new(),
            },
        },
        STEVE,
    );
    let plain = known(steve_joined(), STEVE);
    let minute = Duration::from_secs(60);
    let cases = [
        ("online invite", Some(INVITED), 4 * minute, &credited),
        ("expired online invite", Some(INVITED), 5 * minute, &plain),
        (
            "offline invite",
            Some(INVITED_OFFLINE),
            60 * minute,
            &credited,
        ),
        (
            "refused invite",
            Some("Your guild is full!"),
            minute,
            &plain,
        ),
        ("invite sent in the game by hand", None, minute, &plain),
    ];
    for (label, answer, after, card) in cases {
        let (mut core, now) = ready_core_with(named());
        if let Some(answer) = answer {
            invite(&mut core, "Steve", now);
            core.handle(line(answer), now);
        }
        let joined = now + after;
        let mut actions = core.handle(line(JOINED), joined);
        actions.extend(core.handle(Event::Tick, joined + Duration::from_secs(1)));
        assert_eq!(
            the_join_card(actions),
            std::slice::from_ref(card),
            "{label}"
        );
    }
}

#[test]
fn the_officer_is_named_once() {
    let (mut core, now) = ready_core_with(named());
    invite(&mut core, "Steve", now);
    core.handle(line(INVITED), now);
    core.handle(line(JOINED), now);
    core.handle(line("[VIP] Steve left the guild!"), now);
    let mut actions = core.handle(line(JOINED), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    assert_eq!(the_join_card(actions), [known(steve_joined(), STEVE)]);
}

#[test]
fn an_invite_goes_out_unchecked_when_mojang_cannot_answer() {
    let fetch = || Fetch::UuidOfName("steve".into());
    let cases = [
        ("rate limited", fetched_with_limit(fetch(), 429, "", None)),
        (
            "no answer",
            Event::Fetched(Fetched {
                fetch: fetch(),
                result: Err("timed out".into()),
            }),
        ),
    ];
    for (label, unavailable) in cases {
        let (mut core, now) = ready_core();
        invite(&mut core, "steve", now);
        assert_eq!(
            sends(core.handle(unavailable, now)),
            [Action::SendInGame("g invite steve".into())],
            "{label}"
        );
        // Without the directory, the reply names the player as the officer wrote it.
        let reply = "Invited steve, who has 5m to accept.";
        assert_eq!(
            core.handle(line(INVITED), now)[..2],
            [
                result("t1", "Invite", reply, GREEN),
                audit("Invite", "/invite steve", reply, GREEN),
            ],
            "{label}"
        );
    }
}
