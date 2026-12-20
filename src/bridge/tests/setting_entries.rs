use super::panel::{AVATAR, open, panel_press};
use super::*;

// The change of each setting entry: its lines between the title and the footer.
pub(super) fn audits(actions: &[Action]) -> Vec<String> {
    actions
        .iter()
        .filter_map(|action| match action {
            Action::Audit { card, .. } => {
                let text = card_text(card);
                Some(match text.rsplit_once('\n') {
                    Some((change, footer)) if footer.starts_with("-# ") => change.into(),
                    _ => text,
                })
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_setting_change_leaves_an_entry_with_the_admins_avatar_and_no_buttons() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    let actions = core.handle(panel_press("set:discord.join_roles", &["5"], "b1"), now);
    let entry = Card {
        footnote: None,
        spaced: false,
        color: Some(YELLOW),
        head: Some(CardHead::Picture(AVATAR.into())),
        waits: None,
        sections: vec![
            "**Setting changed**\n\
            Join roles · Members › Role sync\n\
            **Before:** none\n\
            **After:** <@&5>\n\
            -# By <@7> · <t:1700000002:f>"
                .into(),
        ],
        buttons: Vec::new(),
    };
    assert!(actions.contains(&audited(entry)), "{actions:?}");
}

#[test]
fn each_kind_of_setting_shows_its_change_in_the_audit_entry() {
    let cases: &[(&str, &[&str], &str)] = &[
        (
            "set:discord.officer_channel",
            &["99"],
            "Officer channel · Chat › Channels\n**Before:** <#43>\n**After:** <#99>",
        ),
        (
            "set:guild_notifications.channel",
            &[],
            "Guild notifications channel · Chat › Channels\n**Before:** <#42>\n**After:** the guild channel",
        ),
        (
            "set:discord.verified_role",
            &["5"],
            "Verified role · Members › Role sync\n**Before:** none\n**After:** <@&5>",
        ),
        (
            "set:discord.admin_roles",
            &["22", "23"],
            "Admin roles · Members › Staff › Access\n**Before:** <@&22>\n**After:** <@&22>, <@&23>",
        ),
        (
            "rank:Officer",
            &["5"],
            "Rank roles · Members › Role sync › Rank roles\n**Before:** none\n**After:** Officer <@&5>",
        ),
        (
            "toggle:approval.kick",
            &[],
            "Approval of kicks · Members › Staff › Limits\n**Before:** off\n**After:** on",
        ),
        (
            "set:relay.link_encoder",
            &["none"],
            "Link format · Chat › Messages\n**Before:** Pridge\n**After:** [link] and [image]",
        ),
        (
            "set:guild_notifications.logins",
            &["off"],
            "Login notices · Chat › Guild notifications\n**Before:** latest only\n**After:** off",
        ),
        (
            "text:commands.prefix",
            &[" ? "],
            "Command prefix · Chat › Messages\n**Before:** `!`\n**After:** `?`",
        ),
        (
            "text:relay.filtered_words",
            &["bad, worse\nworst"],
            "Filtered words · Chat › Messages\n**Added:** 3\n**Removed:** 0",
        ),
        (
            "text:joining.min_level",
            &[" 100 "],
            "Minimum SkyBlock level · Members › Joining\n**Before:** none\n**After:** 100",
        ),
        (
            "text:joining.welcome_template",
            &["Hi {player}"],
            "Welcome template · Members › Joining\n**Before:** `Welcome to the guild, {player}!`\n**After:** `Hi {player}`",
        ),
        (
            "text:inactivity.max_duration",
            &["2 weeks"],
            "Longest inactivity notice · Members › Member list\n**Before:** 30d\n**After:** 14d",
        ),
        (
            "text:limits.mutes",
            &["OFF"],
            "Mute limit · Members › Staff › Limits\n**Before:** 20 a day\n**After:** off",
        ),
        (
            "text:limits.kicks",
            &["3"],
            "Kick limit · Members › Staff › Limits\n**Before:** 10 a day\n**After:** 3 a day",
        ),
        (
            "text:purge.last_seen_days",
            &["1"],
            "Last seen condition · Members › Purge\n**Before:** off\n**After:** 1 day",
        ),
        (
            "text:purge.new_member_days",
            &["14"],
            "New member protection · Members › Purge\n**Before:** off\n**After:** 14 days",
        ),
        (
            "text:purge.min_experience",
            &["75000"],
            "Guild experience condition · Members › Purge\n**Before:** off\n**After:** 75,000",
        ),
    ];
    for (control, values, expected) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(panel_press(control, values, "b1"), now);
        assert_eq!(audits(&actions), [*expected], "{control}");
    }
}
