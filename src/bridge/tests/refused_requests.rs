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
        let (mut core, now) = super::auto_links::core_with_auto_link();
        core.handle(
            in_guild_channel(&[(ChannelPermission::ReadMessageHistory, history)]),
            now,
        );
        // A muted member's message gets the mute reply and the notice of the auto-link.
        core.handle(line("[MVP++] Boss has muted [MVP+] PolarBlunk for 1h"), now);
        let actions = core.handle(discord("Alice", "hi"), now);
        assert_eq!(
            answers(actions),
            [(expected, GUILD_CHANNEL); 2],
            "{history}"
        );
    }
}

// The adapter finds the server through the guild channel, and Discord refuses to show a deleted
// channel, so a sync then goes without it.
#[test]
fn a_sync_after_the_guild_channel_was_deleted_names_no_channel() {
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
    let channels: Vec<Option<NonZeroU64>> = (actions.iter())
        .filter_map(|action| match action {
            Action::SyncRoles { channel, .. } => Some(*channel),
            _ => None,
        })
        .collect();
    assert_eq!(channels, [None]);
}
