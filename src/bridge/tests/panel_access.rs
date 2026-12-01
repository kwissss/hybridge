use super::panel::{PANEL, click, input, open};
use super::*;

#[test]
fn a_manager_of_another_server_cannot_open_the_panel() {
    let (mut core, now) = ready_core();
    // The click comes from a server with only OTHER_CHANNEL, or the bridge's own server.
    let access = |here: NonZeroU64, elsewhere: &[NonZeroU64]| {
        Event::BotAccess(BotAccess {
            manage_roles: true,
            manage_nicknames: true,
            top_role: 5,
            role_positions: HashMap::new(),
            channels: [(here, true)].into(),
            avatar: None,
            elsewhere: elsewhere.iter().copied().collect(),
        })
    };
    core.handle(access(OTHER_CHANNEL, &[GUILD_CHANNEL]), now);
    assert_eq!(
        core.handle(input("open:overview", &[], &[], true, "t1"), now),
        [Action::Respond {
            interaction: Interaction {
                id: NonZeroU64::new(PANEL).unwrap(),
                token: "t1".into(),
            },
            response: Response::Embed {
                embed: answer(
                    "Settings",
                    "This bridge belongs to another Discord server, so its settings cannot change here.",
                    RED,
                ),
                ephemeral: true,
            },
        }]
    );
    core.handle(access(GUILD_CHANNEL, &[OTHER_CHANNEL]), now);
    open(&mut core, now);
}

#[test]
fn a_deleted_guild_channel_keeps_the_panel_open_to_its_server() {
    let (mut core, now) = ready_core();
    core.handle(
        Event::BotAccess(BotAccess {
            channels: [(OFFICER_CHANNEL, true)].into(),
            elsewhere: [OTHER_CHANNEL].into(),
            ..BotAccess::default()
        }),
        now,
    );
    open(&mut core, now);
}

#[test]
fn a_form_does_not_keep_the_panel_open_past_its_token() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    // A form opened later and then dismissed sends nothing more.
    core.handle(
        click("form:commands.prefix", &[], "b1"),
        now + Duration::from_secs(540),
    );
    let closed = core.handle(Event::Tick, now + Duration::from_secs(600));
    assert!(
        closed
            .iter()
            .any(|action| matches!(action, Action::EditPanel { token, .. } if token == "t1")),
        "{closed:?}"
    );
}
