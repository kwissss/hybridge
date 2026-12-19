use super::panel::{click, open};
use super::*;

pub(super) fn audits(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { card, .. } => Some(card_text(card)),
            _ => None,
        })
        .collect()
}

#[test]
fn each_kind_of_setting_shows_its_change_in_the_audit_entry() {
    let cases: &[(&str, &[&str], &str)] = &[
        (
            "set:discord.officer_channel",
            &["99"],
            "<@7> changed the officer channel from <#43> to <#99>.",
        ),
        (
            "set:guild_notifications.channel",
            &[],
            "<@7> changed the guild notifications channel from <#42> to the guild channel.",
        ),
        (
            "set:discord.verified_role",
            &["5"],
            "<@7> changed the verified role from none to <@&5>.",
        ),
        (
            "set:discord.admin_roles",
            &["22", "23"],
            "<@7> changed the admin roles from <@&22> to <@&22>, <@&23>.",
        ),
        (
            "rank:Officer",
            &["5"],
            "<@7> changed the rank roles from none to Officer <@&5>.",
        ),
        (
            "toggle:approval.kick",
            &[],
            "<@7> changed the approval of kicks from off to on.",
        ),
        (
            "set:relay.link_encoder",
            &["none"],
            "<@7> changed the link format from Pridge to [link] and [image].",
        ),
        (
            "set:guild_notifications.logins",
            &["off"],
            "<@7> changed the login notices from latest only to off.",
        ),
        (
            "text:commands.prefix",
            &[" ? "],
            "<@7> changed the command prefix from `!` to `?`.",
        ),
        (
            "text:relay.filtered_words",
            &["bad, worse\nworst"],
            "<@7> changed the filtered words: 3 added, 0 removed.",
        ),
        (
            "text:joining.min_level",
            &[" 100 "],
            "<@7> changed the minimum SkyBlock level from none to 100.",
        ),
        (
            "text:joining.welcome_template",
            &["Hi {player}"],
            "<@7> changed the welcome template from `Welcome to the guild, {player}!` to `Hi {player}`.",
        ),
        (
            "text:inactivity.max_duration",
            &["2 weeks"],
            "<@7> changed the longest inactivity notice from 30d to 14d.",
        ),
        (
            "text:limits.mutes",
            &["OFF"],
            "<@7> changed the mute limit from 20 a day to off.",
        ),
        (
            "text:limits.kicks",
            &["3"],
            "<@7> changed the kick limit from 10 a day to 3 a day.",
        ),
        (
            "text:purge.last_seen_days",
            &["1"],
            "<@7> changed the last seen condition from off to 1 day.",
        ),
        (
            "text:purge.new_member_days",
            &["14"],
            "<@7> changed the new member protection from off to 14 days.",
        ),
        (
            "text:purge.min_experience",
            &["75000"],
            "<@7> changed the guild experience condition from off to 75,000.",
        ),
    ];
    for (control, values, expected) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(click(control, values, "b1"), now);
        assert_eq!(audits(&actions), [*expected], "{control}");
    }
}
