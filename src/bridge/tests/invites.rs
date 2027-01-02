use super::bans::{ban, steve};
use super::join_requests::JOINED;
use super::members_page::BRIDGE_ACCOUNT;
use super::moderation::{
    OFFICER, audit, deferred_privately, officer_slash, refused, result, slash_interaction,
};
use super::old_name_bridge::{Bridge, NEW_NAME, guild_of, kept};
use super::*;

// From research of Hypixel's replies to /g invite, not captured, because the test guild has no
// second account to invite.
pub(super) const INVITED: &str =
    "You invited [VIP] Steve to your guild. They have 5 minutes to accept.";
const INVITED_OFFLINE: &str = "You sent an offline invite to [VIP] Steve! They will have 5 minutes to accept once they come online!";

// The player directory knows Steve and the bridge account, but neither has a last seen time.
pub(super) fn named() -> Kept {
    Kept {
        player_names: [(STEVE, "Steve"), (BRIDGE_ACCOUNT, "TIDEWATERRRRRRRR")]
            .into_iter()
            .map(|(uuid, name)| PlayerName {
                uuid,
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

// The audit entry of an officer's invite, with the head once the player directory knows them.
fn invite_entry(player: &str, uuid: Option<PlayerUuid>, reply: &str, color: u32) -> Action {
    invite_entry_at(player, uuid, reply, color, 2)
}

fn invite_entry_at(
    player: &str,
    uuid: Option<PlayerUuid>,
    reply: &str,
    color: u32,
    at: u64,
) -> Action {
    let title = if color == GREEN {
        "Player invited"
    } else {
        "Invite"
    };
    entry_at(
        title,
        reply,
        color,
        uuid,
        &[("Player", player), ("By", "<@7>")],
        at,
    )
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
            "Invited Steve. They're offline, and have 5m to accept once they're on.",
            GREEN,
        ),
        (
            "research: in another guild",
            "Steve",
            "[VIP] Steve is already in another guild!",
            "Steve is in another guild. They must leave it first.",
            RED,
        ),
        (
            "captured: already in this guild",
            "TIDEWATERRRRRRRR",
            "[VIP+] TIDEWATERRRRRRRR is already in your guild!",
            "TIDEWATERRRRRRRR is already in the guild.",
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
            "Steve blocks guild invites. Ask them to allow them in their Hypixel social settings.",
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
            "The bridge account's guild rank can't invite. Give it that permission in the game.",
            RED,
        ),
        (
            "research: no permission for guild commands",
            "Steve",
            "Your guild rank does not have permission to use this!",
            "The bridge account's guild rank can't invite. Give it that permission in the game.",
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
        // Hypixel never answered the member list of the login, so the bridge knows no members.
        let now = now + Duration::from_secs(10);
        core.handle(Event::Tick, now);
        let uuid = match player {
            "Steve" => STEVE,
            _ => members_page::BRIDGE_ACCOUNT,
        };
        assert_eq!(
            invite(&mut core, player, now),
            [
                deferred_privately("t1"),
                Action::SendInGame(format!("g invite {uuid}")),
            ],
            "{label}"
        );
        assert_eq!(
            core.handle(line(answer), now)[..2],
            [
                result(slash_interaction("t1"), "Invite", reply, color),
                invite_entry_at(player, Some(uuid), reply, color, 12),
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
                refused("Invite", reply),
                invite_entry("Steve", Some(STEVE), reply, RED),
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
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    let (mut core, now) = ready_core();
    invite(&mut core, "NoSuchPlayer123", now);
    let unknown = include_str!("fixtures/mojang_unknown.json");
    let fetch = Fetch::UuidOfName("nosuchplayer123".into());
    let reply = "No player is named NoSuchPlayer123.";
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [
            result(slash_interaction("t1"), "Invite", reply, RED),
            invite_entry("NoSuchPlayer123", None, reply, RED),
        ]
    );
}

#[test]
fn a_join_after_an_invite_from_the_bridge_names_the_officer() {
    let credited = Action::PostCard {
        channel: GUILD_CHANNEL,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(GREEN),
            head: None,
            waits: None,
            sections: vec![
                "### 👋 [VIP] Steve joined the guild!".into(),
                "Invited by <@7>".into(),
            ],
            buttons: Vec::new(),
        },
    };
    let plain = steve_joined();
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
    assert_eq!(the_join_card(actions), [steve_joined()]);
}

#[test]
fn an_invite_goes_out_unchecked_when_mojang_cannot_answer() {
    let fetch = || Fetch::UuidOfName("steve".into());
    let cases = [
        ("server error", fetched_with_limit(fetch(), 503, "", None)),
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
                result(slash_interaction("t1"), "Invite", reply, GREEN),
                invite_entry("steve", None, reply, GREEN),
            ],
            "{label}"
        );
    }
}

pub(super) fn prefix_invite(player: &str, roles: &[u64]) -> Event {
    Event::DiscordMessage(Box::new(DiscordMessage {
        user: OFFICER,
        roles: roles
            .iter()
            .map(|&role| NonZeroU64::new(role).unwrap())
            .collect(),
        ..message(&format!("!invite {player}"))
    }))
}

pub(super) fn in_channel(card: Card) -> Action {
    Action::Reply {
        channel: GUILD_CHANNEL,
        message: MESSAGE_ID,
        card,
    }
}

#[test]
fn an_officer_invites_with_the_prefix_and_hears_the_outcome_in_the_channel() {
    let (mut core, now) = ready_core_with(named());
    let actions = core.handle(prefix_invite("Steve", &[OFFICER_ROLE]), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
    let reply = "Invited Steve, who has 5m to accept.";
    assert_eq!(
        core.handle(line(INVITED), now)[..2],
        [
            in_channel(answer("Invite", reply, GREEN)),
            invite_entry("Steve", Some(STEVE), reply, GREEN),
        ]
    );
}

#[test]
fn an_invite_with_the_prefix_refuses_in_the_channel_after_the_checks() {
    let (mut core, now) = ready_core_with(seen_members(&[(STEVE, "Steve", 1_700_000_000)]));
    let reply = "Steve is already in the guild.";
    assert_eq!(
        without_saves(core.handle(prefix_invite("steve", &[OFFICER_ROLE]), now)),
        [
            in_channel(answer("Invite", reply, RED)),
            invite_entry("Steve", Some(STEVE), reply, RED),
        ]
    );
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(prefix_invite("steve", &[OFFICER_ROLE]), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    let unknown = include_str!("fixtures/mojang_unknown.json");
    let fetch = Fetch::UuidOfName("steve".into());
    let reply = "No player is named steve.";
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [
            in_channel(answer("Invite", reply, RED)),
            invite_entry("steve", None, reply, RED),
        ]
    );
}

#[test]
fn a_non_officer_is_refused_and_the_game_never_sees_the_invite() {
    let (mut core, now) = ready_core_with(named());
    let text = "Only officers can use /invite.";
    assert_eq!(
        core.handle(prefix_invite("Steve", &[]), now),
        [
            in_channel(refused_card("Only officers can use `/invite`.")),
            audit("Invite", "/invite Steve", text, RED),
        ]
    );
    assert_eq!(sends_over_time(&mut core, vec![], now), []);
}

#[test]
fn an_invite_with_the_prefix_in_the_game_answers_to_use_it_in_discord() {
    let (mut core, now) = ready_core_with(named());
    let actions = core.handle(line("Guild > [VIP] Steve: !invite Alex"), now);
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Use !invite in Discord.")]
    );
}

#[test]
fn a_join_after_an_invite_with_the_prefix_names_the_officer() {
    let (mut core, now) = ready_core_with(named());
    core.handle(prefix_invite("Steve", &[OFFICER_ROLE]), now);
    core.handle(line(INVITED), now);
    let mut actions = core.handle(line(JOINED), now);
    actions.extend(core.handle(Event::Tick, now + Duration::from_secs(1)));
    let card = the_join_card(actions);
    let [Action::PostCard { card, .. }] = card.as_slice() else {
        panic!("one join card, got {card:?}")
    };
    assert_eq!(card.sections[1], "Invited by <@7>");
}

// The member list shows Steve by an old name, so an invite is not refused for a last seen time.
#[test]
fn an_invite_goes_out_for_a_member_behind_an_old_name() {
    let mut bridge = Bridge::new((settings(), kept(&[NEW_NAME], &[STEVE])));
    bridge
        .list_with_old_names(&["OldSteve"])
        .handle(guild_of(&[BRIDGE_ACCOUNT, STEVE]))
        .wait(Duration::from_secs(90))
        .forget()
        .handle(officer_slash("invite", &["Steve"], "t1"));
    let invite = Action::SendInGame(format!("g invite {STEVE}"));
    assert!(bridge.actions.contains(&invite), "{:?}", bridge.actions);
}
