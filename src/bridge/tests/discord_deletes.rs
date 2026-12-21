use super::feature_permissions::page;
use super::*;

#[test]
fn a_deleted_guild_channel_relays_nothing_and_says_it_was_deleted() {
    let (mut core, now) = ranked_core_with((settings(), ranked_kept()));
    page(&mut core, "overview", now);
    let without_guild_channel = BotAccess {
        channels: [(OFFICER_CHANNEL, true), (LOG_CHANNEL, true)].into(),
        ..BotAccess::default()
    };
    core.handle(access_on(SERVER, without_guild_channel), now);
    assert_eq!(relay(&mut core, line("Guild > Steve [Member]: hi")), []);
    let overview = page(&mut core, "overview", now);
    assert!(
        overview.contains(
            "↳ ⚠️ **The guild channel is off** because the channel was deleted. Pick a new one."
        ),
        "{overview}"
    );
}
