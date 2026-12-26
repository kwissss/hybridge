use super::panel::{open, panel_press};
use super::*;

// The next start refuses equal prefixes that no stored setting parts.
#[test]
fn a_reset_that_makes_both_prefixes_the_same_changes_nothing() {
    const SAME: &str = "A reset would make the Soopy prefix and the command prefix the same. \
                        Change the other settings one by one.";
    let start = |command: &str, soopy: &str| {
        settings()
            .with_coleweight(true)
            .with_soopy_commands(true)
            .with_command_prefix(command.into())
            .with_soopy_prefix(soopy.into())
    };
    let cases = [
        (
            "commands",
            start("-", "+"),
            vec![Key::Prefix, Key::SoopyCommands],
            None,
        ),
        (
            "commands",
            start(".", "!"),
            vec![Key::SoopyPrefix, Key::SoopyCommands],
            None,
        ),
        // The reset turns Soopy commands off too.
        (
            "commands",
            start("-", "+"),
            vec![Key::Prefix],
            Some(vec!["soopy.enabled", "soopy.prefix"]),
        ),
        (
            "commands",
            start("-", "+"),
            vec![Key::SoopyCommands],
            Some(vec!["commands.prefix", "soopy.prefix"]),
        ),
        // Another page resets while a stored command prefix is the Soopy prefix.
        (
            "joining",
            start("-", "-").with_auto_accept(true),
            vec![Key::SoopyCommands],
            Some(vec!["joining.auto_accept"]),
        ),
    ];
    for (page, start, locked, reset) in cases {
        let sources = locked.iter().map(|&key| {
            let var = "HYBRIDGE__X".into();
            (key, crate::config::Source::Env { var })
        });
        let (mut core, now) = ready_core_with(start.with_sources(sources.collect()));
        open(&mut core, now);
        core.handle(panel_press(&format!("area:{page}"), &[], "b1"), now);
        core.handle(panel_press(&format!("reset:{page}"), &[], "b2"), now);
        let control = format!("confirm_reset:{page}");
        let actions = core.handle(panel_press(&control, &[], "b3"), now);
        let saved: Vec<&str> = (actions.iter())
            .filter_map(|action| match action {
                Action::SaveSetting(change) => Some(change.setting.as_str()),
                _ => None,
            })
            .collect();
        let told = actions.iter().any(|action| {
            matches!(action, Action::Respond { response: Response::PrivateCard(card), .. }
                if card_text(card).contains(SAME))
        });
        assert_eq!(told, reset.is_none(), "{page} {locked:?}: {actions:?}");
        assert_eq!(saved, reset.unwrap_or_default(), "{page} {locked:?}");
    }
}
