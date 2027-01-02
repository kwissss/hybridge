use super::panel::{open, panel_press};
use super::*;

type Facts = &'static [(&'static str, &'static str)];

// The change of each setting entry: the setting with its page, and the facts up to who made it.
pub(super) fn audits(actions: &[Action]) -> Vec<String> {
    (entry_texts(actions).iter())
        .filter_map(|entry| {
            let (_, facts) = entry.split_once("**Setting** · ")?;
            facts.rsplit_once("\n**By** · ")
        })
        .map(|(change, _)| change.into())
        .collect()
}

#[test]
fn a_setting_change_leaves_an_entry_with_the_icon_of_its_page_and_no_buttons() {
    let cases: [(&str, &[&str], &str, Facts); 2] = [
        (
            "set:discord.join_roles",
            &["5"],
            "🎭",
            &[
                ("Setting", "Join roles · Members › Role sync"),
                ("Before", "none"),
                ("After", "<@&5>"),
                ("By", "<@7>"),
            ],
        ),
        (
            "text:relay.filtered_words",
            &["bad, worse"],
            "📨",
            &[
                ("Setting", "Filtered words · Chat › Messages"),
                ("Added", "2"),
                ("Removed", "0"),
                ("By", "<@7>"),
            ],
        ),
    ];
    for (control, values, icon, facts) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(panel_press(control, values, "b1"), now);
        let entry = log_entry(icon, "Setting changed", YELLOW, None, facts, 2);
        assert!(actions.contains(&entry), "{actions:?}");
    }
}

#[test]
fn each_kind_of_setting_shows_its_change_in_the_audit_entry() {
    let cases: &[(&str, &[&str], &str)] = &[
        (
            "set:discord.officer_channel",
            &["99"],
            "Officer channel · Chat › Channels\n**Before** · <#43>\n**After** · <#99>",
        ),
        (
            "set:discord.verified_role",
            &["5"],
            "Verified role · Members › Role sync\n**Before** · none\n**After** · <@&5>",
        ),
        (
            "set:discord.admin_roles",
            &["22", "23"],
            "Admin roles · Staff › Access\n**Before** · <@&22>\n**After** · <@&22>, <@&23>",
        ),
        (
            "rank:Officer",
            &["5"],
            "Rank roles · Members › Role sync › Rank roles\n**Before** · none\n**After** · Officer <@&5>",
        ),
        (
            "toggle:approval.kick",
            &[],
            "Approval of kicks · Staff › Limits\n**Before** · off\n**After** · on",
        ),
        (
            "set:relay.link_encoder",
            &["none"],
            "Link format · Chat › Messages\n**Before** · Pridge\n**After** · [link] and [image]",
        ),
        (
            "set:guild_notifications.logins",
            &["off"],
            "Login notices · Chat › Guild notifications\n**Before** · grouped\n**After** · off",
        ),
        (
            "text:commands.prefix",
            &[" ? "],
            "Command prefix · Chat › Commands\n**Before** · `!`\n**After** · `?`",
        ),
        (
            "text:relay.filtered_words",
            &["bad, worse\nworst"],
            "Filtered words · Chat › Messages\n**Added** · 3\n**Removed** · 0",
        ),
        (
            "text:joining.min_level",
            &[" 100 "],
            "Minimum SkyBlock level · Members › Joining\n**Before** · none\n**After** · 100",
        ),
        (
            "text:joining.welcome_template",
            &["Hi {player}"],
            "Welcome template · Members › Joining\n**Before** · `Welcome to the guild, {player}!`\n**After** · `Hi {player}`",
        ),
        (
            "text:inactivity.max_duration",
            &["2 weeks"],
            "Longest inactivity notice · Members › Member list\n**Before** · 30d\n**After** · 14d",
        ),
        (
            "text:limits.mutes",
            &["OFF"],
            "Mute limit · Staff › Limits\n**Before** · 20 a day\n**After** · off",
        ),
        (
            "text:limits.kicks",
            &["3"],
            "Kick limit · Staff › Limits\n**Before** · 10 a day\n**After** · 3 a day",
        ),
        (
            "text:purge.last_seen_days",
            &["1"],
            "Last seen condition · Members › Purge\n**Before** · off\n**After** · 1 day",
        ),
        (
            "text:purge.new_member_days",
            &["14"],
            "New member protection · Members › Purge\n**Before** · off\n**After** · 14 days",
        ),
        (
            "text:purge.min_experience",
            &["75000"],
            "Guild experience condition · Members › Purge\n**Before** · off\n**After** · 75,000",
        ),
    ];
    for (control, values, expected) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(panel_press(control, values, "b1"), now);
        assert_eq!(audits(&actions), [*expected], "{control}");
    }
}
