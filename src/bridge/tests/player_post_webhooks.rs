use super::*;

fn prepared(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::PrepareWebhook(_)))
        .collect()
}

// The first post as the player then finds its webhook at once.
#[test]
fn the_first_discord_connect_prepares_the_webhook_of_each_bridge_channel() {
    let cases = [
        (
            ChatLook::AsPlayer,
            vec![
                Action::PrepareWebhook(GUILD_CHANNEL),
                Action::PrepareWebhook(OFFICER_CHANNEL),
            ],
        ),
        (ChatLook::Card, vec![]),
        (ChatLook::Embed, vec![]),
    ];
    for (look, expected) in cases {
        let mut core = core_from(settings().with_chat_look(look));
        let now = Instant::now();
        assert_eq!(
            prepared(core.handle(Event::Connected(Side::Discord), now)),
            expected,
            "{look:?}"
        );
    }
}

#[test]
fn a_discord_reconnect_prepares_no_webhook() {
    let mut core = core_from(settings().with_chat_look(ChatLook::AsPlayer));
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    core.handle(Event::Connected(Side::Discord), at(0));
    core.handle(Event::Disconnected(Side::Discord), at(1));
    assert_eq!(
        prepared(core.handle(Event::Connected(Side::Discord), at(2))),
        []
    );
}
