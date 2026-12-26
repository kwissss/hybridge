use super::fun::steve_types;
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

// The signs that a prefix can be.
const SIGNS: &str = "!?.-+$%&=*_~>";

#[test]
fn the_form_of_a_prefix_takes_one_of_the_signs() {
    for setting in ["commands.prefix", "soopy.prefix"] {
        let submitted = |text: &str| {
            // The form saves no value that the setting has already.
            let start = settings()
                .with_command_prefix("before".into())
                .with_soopy_prefix("before".into());
            let (mut core, now) = ready_core_with(start);
            open(&mut core, now);
            core.handle(panel_press(&format!("text:{setting}"), &[text], "b1"), now)
        };
        for sign in SIGNS.chars() {
            let actions = submitted(&sign.to_string());
            let saved = actions.iter().find_map(|action| match action {
                Action::SaveSetting(change) => Some(change),
                _ => None,
            });
            let saved = saved.unwrap_or_else(|| panic!("{setting} {sign}: {actions:?}"));
            // The store keeps no default.
            let default = matches!(
                (setting, sign),
                ("commands.prefix", '!') | ("soopy.prefix", '-')
            );
            let kept = (!default).then(|| sign.to_string());
            assert_eq!((saved.setting.as_str(), &saved.new), (setting, &kept));
        }
        for text in ["hb!", "!!", "a", "/", "@", "#", ",", "|", "`", "§", " ", ""] {
            let actions = submitted(text);
            let [
                Action::Respond {
                    response: Response::PrivateCard(card),
                    ..
                },
            ] = actions.as_slice()
            else {
                panic!("{setting} {text:?}: {actions:?}");
            };
            assert_eq!(
                card_text(card),
                "Use one of these signs: ! ? . - + $ % & = * _ ~ >",
                "{setting} {text:?}"
            );
        }
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(panel_press(&format!("form:{setting}"), &[], "b1"), now);
        let [
            Action::PanelRespond {
                response: PanelResponse::Form { fields, .. },
                ..
            },
        ] = actions.as_slice()
        else {
            panic!("{setting}: {actions:?}");
        };
        assert_eq!(fields[0].label, "One of ! ? . - + $ % & = * _ ~ >");
        assert_eq!(fields[0].max_length, 1);
    }
}

#[test]
fn a_command_with_each_sign_answers_from_the_game_and_from_discord() {
    for sign in SIGNS.chars() {
        let start = || (settings().with_command_prefix(sign.into()), knows_steve());
        let typed = format!("{sign}boop");
        let hint = format!("Name a player, for example {sign}boop PolarBlunk.");
        let (mut core, now) = settled_core_with(start());
        let actions = core.handle(steve_types(&typed), now);
        let sent = sends_over_time(&mut core, actions, now);
        assert_eq!(sent, [gc(&hint)], "{sign}");

        let (mut core, now) = settled_core_with(start());
        let actions = core.handle(discord("Alice", &typed), now);
        let sent = sends_over_time(&mut core, actions, now);
        assert_eq!(sent, [gc(&format!("Alice: {typed}")), gc(&hint)], "{sign}");
    }
}
