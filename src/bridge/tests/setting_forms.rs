use super::panel::{PANEL, open, panel_press};
use super::*;

fn form(title: &str, label: &str, value: &str, long: bool, max_length: u16) -> PanelResponse {
    PanelResponse::Form {
        id: String::new(),
        title: title.into(),
        fields: vec![FormField {
            label: label.into(),
            value: value.into(),
            long,
            max_length,
            required: true,
        }],
    }
}

#[test]
fn each_setting_with_text_opens_its_own_form() {
    let cases = [
        (
            "commands.prefix",
            form(
                "Command prefix",
                "1 to 5 characters, no spaces",
                "!",
                false,
                5,
            ),
        ),
        (
            "relay.filtered_words",
            PanelResponse::Form {
                id: String::new(),
                title: "Filtered words".into(),
                fields: vec![FormField {
                    label: "One word or phrase per line".into(),
                    value: "bad\nvery bad".into(),
                    long: true,
                    max_length: 4000,
                    required: false,
                }],
            },
        ),
        (
            "joining.min_level",
            form(
                "Minimum SkyBlock level",
                "For auto-accept and the waitlist, 0 for none",
                "0",
                false,
                3,
            ),
        ),
        (
            "joining.welcome_template",
            form(
                "Welcome message",
                "{player} becomes the player's name",
                "Welcome to the guild, {player}!",
                true,
                252,
            ),
        ),
        (
            "inactivity.max_duration",
            form(
                "Longest inactivity notice",
                "Duration, such as 30d or 2 weeks",
                "30d",
                false,
                32,
            ),
        ),
        (
            "limits.kicks",
            form(
                "Kick limit",
                "Kicks a day for each officer, or off",
                "10",
                false,
                5,
            ),
        ),
        (
            "limits.mutes",
            form(
                "Mute limit",
                "Mutes a day for each officer, or off",
                "20",
                false,
                5,
            ),
        ),
        (
            "limits.bans",
            form(
                "Ban limit",
                "Bans a day for each officer, or off",
                "off",
                false,
                5,
            ),
        ),
        (
            "purge.last_seen_days",
            form(
                "Last seen condition",
                "Most days since last seen, or off",
                "30",
                false,
                10,
            ),
        ),
        (
            "purge.min_experience",
            form(
                "Guild experience condition",
                "Least guild experience in 7 days, or off",
                "off",
                false,
                10,
            ),
        ),
        (
            "purge.new_member_days",
            form(
                "New member protection",
                "Days that a new member is protected, or off",
                "off",
                false,
                10,
            ),
        ),
    ];
    let (mut core, now) = ready_core_with(
        settings()
            .with_filtered_words(vec!["bad".into(), "very bad".into()])
            .with_ban_limit(None)
            .with_last_seen_days(Some(30)),
    );
    open(&mut core, now);
    for (key, expected) in cases {
        let PanelResponse::Form { title, fields, .. } = expected else {
            unreachable!()
        };
        let expected = PanelResponse::Form {
            id: format!("cfg:{PANEL}:text:{key}"),
            title,
            fields,
        };
        let actions = core.handle(panel_press(&format!("form:{key}"), &[], "b1"), now);
        let [Action::PanelRespond { response, .. }] = actions.as_slice() else {
            panic!("{key}: {actions:?}");
        };
        assert_eq!(response, &expected, "{key}");
    }
}

#[test]
fn a_setting_without_text_opens_no_form() {
    let (mut core, now) = ready_core();
    open(&mut core, now);
    for key in [
        "discord.guild_channel",
        "approval.kick",
        "relay.link_encoder",
    ] {
        let actions = core.handle(panel_press(&format!("form:{key}"), &[], "b1"), now);
        assert!(
            !actions.iter().any(|action| matches!(
                action,
                Action::PanelRespond {
                    response: PanelResponse::Form { .. },
                    ..
                }
            )),
            "{key}: {actions:?}"
        );
    }
}

#[test]
fn off_in_any_case_turns_a_limit_or_a_condition_off_in_the_form() {
    for (control, setting) in [
        ("text:limits.mutes", "limits.mutes"),
        ("text:purge.last_seen_days", "purge.last_seen_days"),
    ] {
        let (mut core, now) = ready_core_with(settings().with_last_seen_days(Some(30)));
        open(&mut core, now);
        let actions = core.handle(panel_press(control, &[" OFF "], "b1"), now);
        let saved: Vec<(String, Option<String>)> = actions
            .iter()
            .filter_map(|action| match action {
                Action::SaveSetting(change) => Some((change.setting.clone(), change.new.clone())),
                _ => None,
            })
            .collect();
        let expected = match setting {
            "limits.mutes" => Some("off".to_string()),
            _ => None,
        };
        assert_eq!(saved, [(setting.to_string(), expected)], "{control}");
    }
}

#[test]
fn text_that_a_setting_cannot_read_is_refused_privately() {
    let cases = [
        (
            "text:limits.kicks",
            "few",
            "Write the limit as a whole number, such as 10, or off.",
        ),
        (
            "text:purge.last_seen_days",
            "0",
            "Write a whole number above 0, such as 30, or off.",
        ),
        (
            "text:joining.min_level",
            "high",
            "Write the level as a whole number, such as 100.",
        ),
        (
            "text:commands.prefix",
            "toolong",
            "Write the prefix as 1 to 5 characters without spaces.",
        ),
        (
            "text:commands.prefix",
            "hb.",
            "Hypixel blocks a command such as hb.help as a link, so the prefix can't end in a dot after a letter or digit.",
        ),
        (
            "text:joining.welcome_template",
            " ",
            "Write the welcome message, with {player} for the player's name.",
        ),
    ];
    for (control, value, expected) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(panel_press(control, &[value], "b1"), now);
        let [
            Action::Respond {
                response: Response::PrivateCard(card),
                ..
            },
        ] = actions.as_slice()
        else {
            panic!("{control}: {actions:?}");
        };
        assert_eq!(card_text(card), expected, "{control}");
    }
}
