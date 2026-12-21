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
