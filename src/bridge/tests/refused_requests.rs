use super::*;

fn reactions(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| matches!(action, Action::AddReaction { .. }))
        .collect()
}

#[test]
fn a_reaction_goes_only_where_the_bot_may_react() {
    use ChannelPermission::{AddReactions, ReadMessageHistory};
    let cut = Action::AddReaction {
        channel: GUILD_CHANNEL,
        message: NonZeroU64::new(1).unwrap(),
        emoji: ReactionEmoji::Unicode("✂️"),
    };
    let cases = [
        (
            "both",
            vec![(AddReactions, true), (ReadMessageHistory, true)],
            vec![cut],
        ),
        (
            "no Add Reactions",
            vec![(AddReactions, false), (ReadMessageHistory, true)],
            vec![],
        ),
        (
            "no Read Message History",
            vec![(AddReactions, true), (ReadMessageHistory, false)],
            vec![],
        ),
    ];
    for (case, permissions, expected) in cases {
        let (mut core, now) = ready_core();
        core.handle(in_guild_channel(&permissions), now);
        let long = "word ".repeat(400);
        let actions = core.handle(discord_with_id(1, long.trim()), now);
        assert_eq!(reactions(actions), expected, "{case}");
    }
}

// Discord refuses the removal of a reaction that the bot could not add.
#[test]
fn a_reaction_is_taken_back_only_where_the_bot_may_react() {
    use ChannelPermission::{AddReactions, ReadMessageHistory};
    let cases = [
        (true, true, true),
        (false, true, false),
        (true, false, false),
    ];
    for (react, history, expected) in cases {
        let (mut core, now) = ready_core();
        let permissions = [(AddReactions, react), (ReadMessageHistory, history)];
        core.handle(in_guild_channel(&permissions), now);
        core.handle(discord_with_id(1, "one"), now);
        core.handle(Event::Tick, now + Duration::from_secs(3));
        let actions = core.handle(echo("Alice: one"), now + Duration::from_secs(4));
        assert!(
            actions.contains(&Action::RelayedToGame(Chat::Guild)),
            "{actions:?}"
        );
        let removed = (actions.iter()).any(|a| matches!(a, Action::RemoveReaction { .. }));
        assert_eq!(removed, expected, "{react} {history}");
    }
}

// A reply, or a post in its place, in the guild channel: a card, or the link notice where the
// member takes no DM.
fn answers(actions: Vec<Action>) -> Vec<(&'static str, NonZeroU64)> {
    (actions.into_iter())
        .filter_map(|action| match action {
            Action::Reply { channel, .. }
            | Action::LinkNotice {
                channel,
                message: Some(_),
                ..
            } => Some(("reply", channel)),
            Action::PostCard { channel, .. }
            | Action::LinkNotice {
                channel,
                message: None,
                ..
            } => Some(("post", channel)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_reply_without_read_message_history_goes_as_a_post() {
    let cases = [(true, "reply"), (false, "post")];
    for (history, expected) in cases {
        let (mut core, now) = super::link_notices::core_with_link_notice();
        core.handle(
            in_guild_channel(&[(ChannelPermission::ReadMessageHistory, history)]),
            now,
        );
        // A muted member's message gets the mute reply and the notice of the link.
        core.handle(line("[MVP++] Boss has muted [MVP+] PolarBlunk for 1h"), now);
        let actions = core.handle(discord("Alice", "hi"), now);
        assert_eq!(
            answers(actions),
            [(expected, GUILD_CHANNEL); 2],
            "{history}"
        );
    }
}

#[test]
fn a_sync_after_the_guild_channel_was_deleted_names_the_server() {
    let (settings, kept) = super::roles::synced_settings();
    let (mut core, now) = core_with_bot_access((
        settings,
        Kept {
            bridge_server: Some(SERVER),
            ..kept
        },
    ));
    core.handle(
        access_on(
            SERVER,
            BotAccess {
                manage_roles: true,
                manage_nicknames: true,
                channels: [(OFFICER_CHANNEL, true), (LOG_CHANNEL, true)].into(),
                ..BotAccess::default()
            },
        ),
        now,
    );
    let actions = super::roles::read_members(&mut core, now);
    let servers: Vec<Option<NonZeroU64>> = (actions.iter())
        .filter_map(|action| match action {
            Action::SyncRoles(MemberSync { server, .. }) => Some(*server),
            _ => None,
        })
        .collect();
    assert_eq!(servers, [Some(SERVER)]);
}

fn edits(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| matches!(action, Action::EditMessage { .. }))
        .collect()
}

#[test]
fn an_edit_goes_only_to_a_channel_the_bot_can_view_and_post_in() {
    use super::waitlist::{ONE, edited, sign_up_access};
    let cases = [
        (true, vec![edited(ONE, "1 player is waiting.")]),
        (false, vec![]),
    ];
    for (can_post, expected) in cases {
        let (mut core, now) = connected_core_with(super::offers::queued(&[8, 9]));
        core.handle(sign_up_access(can_post), now);
        let actions = core.handle(super::player_links::press("waitlist:leave", 8), now);
        assert_eq!(edits(actions), expected, "{can_post}");
    }
}

// The bot's access lists the channels of the server, and a DM is none of them.
#[test]
fn an_offer_card_in_a_dm_is_edited_without_access_to_the_sign_up_channel() {
    use super::offers::{DAY, core_with_offer_dm, dm_ref, offer_buttons, offer_card};
    let (mut core, now, dm) = core_with_offer_dm();
    core.handle(posted(&dm, Some(dm_ref())), now);
    core.handle(super::waitlist::sign_up_access(false), now);
    assert_eq!(
        edits(core.handle(Event::Tick, now + DAY)),
        [Action::EditMessage {
            message: dm_ref(),
            card: offer_card(
                "The offer ended after 24 hours. Press Join on the sign-up message to wait again.",
                RED,
                offer_buttons()
            ),
            enabled: false,
            pings: Vec::new(),
        }]
    );
}

#[test]
fn the_sign_up_card_shows_the_current_count_once_the_access_comes_back() {
    use super::waitlist::{ONE, edited, sign_up_access};
    let (mut core, now) = connected_core_with(super::offers::queued(&[8, 9]));
    core.handle(sign_up_access(true), now);
    core.handle(sign_up_access(false), now);
    core.handle(super::player_links::press("waitlist:leave", 8), now);
    assert_eq!(
        edits(core.handle(sign_up_access(true), now)),
        [edited(ONE, "1 player is waiting.")]
    );
    assert_eq!(edits(core.handle(sign_up_access(true), now)), []);
}

// The queue can change while the bot has no access, and the access can come back while the bridge
// is stopped.
#[test]
fn the_sign_up_card_is_edited_once_at_the_first_access_after_a_start() {
    use super::waitlist::{TWO, edited, sign_up_access};
    let current = || edited(TWO, "2 players are waiting.");
    let (mut core, now) = connected_core_with(super::offers::queued(&[8, 9]));
    assert_eq!(edits(core.handle(sign_up_access(true), now)), [current()]);
    assert_eq!(edits(core.handle(sign_up_access(true), now)), []);
    let (mut core, now) = connected_core_with(super::offers::queued(&[8, 9]));
    assert_eq!(edits(core.handle(sign_up_access(false), now)), []);
    assert_eq!(edits(core.handle(sign_up_access(true), now)), [current()]);
}
