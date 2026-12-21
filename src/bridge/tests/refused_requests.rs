use super::*;

fn in_guild_channel(permissions: &[(ChannelPermission, bool)]) -> Event {
    bot_access(BotAccess {
        channel_permissions: (permissions.iter())
            .map(|&(permission, granted)| ((GUILD_CHANNEL, permission), granted))
            .collect(),
        ..BotAccess::default()
    })
}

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

// The card of a reply, or of a post in its place, in the guild channel.
fn answers(actions: Vec<Action>) -> Vec<(&'static str, NonZeroU64)> {
    (actions.into_iter())
        .filter_map(|action| match action {
            Action::Reply { channel, .. } => Some(("reply", channel)),
            Action::PostCard { channel, .. } => Some(("post", channel)),
            _ => None,
        })
        .collect()
}

#[test]
fn a_reply_without_read_message_history_goes_as_a_post() {
    let cases = [(true, "reply"), (false, "post")];
    for (history, expected) in cases {
        let (mut core, now) = connected_core();
        core.handle(
            in_guild_channel(&[(ChannelPermission::ReadMessageHistory, history)]),
            now,
        );
        let actions = core.handle(discord("Alice", "!unlink"), now);
        assert_eq!(answers(actions), [(expected, GUILD_CHANNEL)], "{history}");
    }
}
