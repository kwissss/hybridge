use super::panel::{input, panel_of, text};
use super::*;

#[test]
fn before_a_guild_channel_is_set_another_server_changes_nothing() {
    let mut core = core_from(
        settings()
            .with_guild_channel(None)
            .with_notification_channel(None),
    );
    let now = Instant::now();
    let officer_closed = BotAccess {
        channels: [(OFFICER_CHANNEL, false)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, officer_closed), now);
    core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t1"), now);
    let elsewhere = BotAccess {
        channels: [(OTHER_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(OTHER_SERVER, elsewhere), now);
    assert_eq!(
        relay(&mut core, line("Officer > [VIP] Steve [Officer]: hi")),
        []
    );
    let overview = core.handle(input("open:overview", &[], &[ADMIN_ROLE], false, "t2"), now);
    let shown = text(panel_of(&overview));
    assert!(
        shown.contains("The officer channel is off until the bot can view and post in <#43>."),
        "{shown}"
    );
}
