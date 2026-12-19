use super::panel::{PANEL, audits, click, input, open, panel_of, text};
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
                "Level for auto-accept, 0 for none",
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
        let actions = core.handle(click(&format!("form:{key}"), &[], "b1"), now);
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
        let actions = core.handle(click(&format!("form:{key}"), &[], "b1"), now);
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

#[test]
fn off_in_any_case_turns_a_limit_or_a_condition_off_in_the_form() {
    for (control, setting) in [
        ("text:limits.mutes", "limits.mutes"),
        ("text:purge.last_seen_days", "purge.last_seen_days"),
    ] {
        let (mut core, now) = ready_core_with(settings().with_last_seen_days(Some(30)));
        open(&mut core, now);
        let actions = core.handle(click(control, &[" OFF "], "b1"), now);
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
            "text:joining.welcome_template",
            " ",
            "Write the welcome message, with {player} for the player's name.",
        ),
    ];
    for (control, value, expected) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let actions = core.handle(click(control, &[value], "b1"), now);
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

fn panel_button(id: &str, label: &str, style: Style) -> PanelButton {
    PanelButton {
        id: format!("cfg:{PANEL}:{id}"),
        label: label.into(),
        style,
    }
}

fn last_blocks(actions: &[Action], count: usize) -> Vec<Block> {
    let blocks = &panel_of(actions).blocks;
    blocks[blocks.len() - count..].to_vec()
}

fn joining_changed() -> Settings {
    settings()
        .with_auto_accept(true)
        .with_welcome(true)
        .with_welcome_template("Hi {player}".into())
}

#[test]
fn reset_to_defaults_asks_first_and_resets_every_setting_of_its_page_on_reset() {
    let (mut core, now) = ready_core_with(joining_changed());
    open(&mut core, now);
    core.handle(click("area:joining", &[], "b0"), now);
    let asked = core.handle(click("reset:joining", &[], "b1"), now);
    assert_eq!(audits(&asked), Vec::<String>::new());
    assert_eq!(
        last_blocks(&asked, 2),
        [
            Block::Text("Reset all settings on this page?".into()),
            Block::Buttons(vec![
                panel_button("confirm_reset:joining", "Reset", Style::Danger),
                panel_button("cancel_reset:joining", "Cancel", Style::Secondary),
            ]),
        ]
    );
    let actions = core.handle(click("confirm_reset:joining", &[], "b2"), now);
    assert_eq!(
        audits(&actions),
        [
            "<@7> changed the auto-accept from on to off.",
            "<@7> changed the welcome message from on to off.",
            "<@7> changed the welcome template from `Hi {player}` to `Welcome to the guild, {player}!`.",
        ]
    );
}

#[test]
fn cancel_returns_the_reset_row_and_changes_nothing() {
    let (mut core, now) = ready_core_with(joining_changed());
    open(&mut core, now);
    core.handle(click("area:joining", &[], "b0"), now);
    core.handle(click("reset:joining", &[], "b1"), now);
    let cancelled = core.handle(click("cancel_reset:joining", &[], "b2"), now);
    assert_eq!(audits(&cancelled), Vec::<String>::new());
    assert_eq!(
        last_blocks(&cancelled, 1),
        [Block::Buttons(vec![
            panel_button("area:members_topic", "Back", Style::Secondary),
            panel_button("reset:joining", "Reset to defaults", Style::Danger),
        ])]
    );
}

// A new setting in the table shows on its page without an edit of the page.
#[test]
fn each_page_shows_each_of_its_settings() {
    let var = |key: Key| format!("HYBRIDGE__{}", key.name().to_uppercase());
    let (mut core, now) = ready_core_with(
        settings().with_sources(
            KEYS.into_iter()
                .map(|key| (key, Source::Env { var: var(key) }))
                .collect(),
        ),
    );
    let pages = [
        (Key::GuildChannel, "channels"),
        (Key::OfficerChannel, "channels"),
        (Key::LogChannel, "bridge_topic"),
        (Key::NotificationChannel, "channels"),
        (Key::OfficerRoles, "access"),
        (Key::AdminRoles, "access"),
        (Key::KickLimit, "limits"),
        (Key::MuteLimit, "limits"),
        (Key::BanLimit, "limits"),
        (Key::KickApproval, "limits"),
        (Key::BanApproval, "limits"),
        (Key::DemoteApproval, "limits"),
        (Key::VerifiedRole, "roles"),
        (Key::GuildMemberRoles, "roles"),
        (Key::JoinRoles, "roles"),
        (Key::RankRoles, "rank_roles"),
        (Key::SyncNicknames, "nicknames"),
        (Key::NicknameExemptRoles, "nicknames"),
        (Key::AutoLink, "roles"),
        (Key::Prefix, "messages"),
        (Key::ChatStyle, "messages"),
        (Key::LinkEncoder, "messages"),
        (Key::FilteredWords, "messages"),
        (Key::LoginNotices, "notifications"),
        (Key::HypixelStatus, "news"),
        (Key::SkyBlockUpdates, "news"),
        (Key::AutoAccept, "joining"),
        (Key::MinLevel, "joining"),
        (Key::WaitlistChannel, "joining"),
        (Key::Welcome, "joining"),
        (Key::WelcomeTemplate, "joining"),
        (Key::MaxInactivity, "members"),
        (Key::PurgeLastSeen, "purge"),
        (Key::PurgeExperience, "purge"),
        (Key::PurgeNewMembers, "purge"),
        (Key::ProtectedRanks, "purge"),
        (Key::AutoRanks, "auto_ranks"),
    ];
    let listed: Vec<Key> = pages.iter().map(|(key, _)| *key).collect();
    assert!(
        KEYS.iter().all(|key| listed.contains(key)),
        "a key has no page here"
    );
    for (key, page) in pages {
        let opened = core.handle(
            input(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        let shown = text(panel_of(&opened));
        assert!(
            shown.contains(&format!("Set by `{}`", var(key))),
            "{key:?} on {page}: {shown}"
        );
    }
}

// Each pick-one setting's menu, then each choice picked in turn with its name in the audit entry.
#[test]
fn each_choice_of_a_pick_one_setting_shows_its_label_and_its_name() {
    type Pairs = &'static [(&'static str, &'static str)];
    let cases: [(&str, &str, &str, Pairs, Pairs); 3] = [
        (
            "messages",
            "relay.chat_style",
            "embed",
            &[
                ("Embed with head and name", "embed"),
                ("Card with name", "card"),
                ("Card as the player", "player_card"),
                ("Text as the player", "player"),
            ],
            &[
                ("card", "<@7> changed the chat style from embed to card."),
                (
                    "player_card",
                    "<@7> changed the chat style from card to card as the player.",
                ),
                (
                    "player",
                    "<@7> changed the chat style from card as the player to text as the player.",
                ),
                (
                    "embed",
                    "<@7> changed the chat style from text as the player to embed.",
                ),
            ],
        ),
        (
            "messages",
            "relay.link_encoder",
            "pridge",
            &[("Pridge links", "pridge"), ("[link] and [image]", "none")],
            &[
                (
                    "none",
                    "<@7> changed the link format from Pridge to [link] and [image].",
                ),
                (
                    "pridge",
                    "<@7> changed the link format from [link] and [image] to Pridge.",
                ),
            ],
        ),
        (
            "notifications",
            "guild_notifications.logins",
            "latest",
            &[
                ("All logins and logouts", "on"),
                ("Only each player's latest", "latest"),
                ("Off", "off"),
            ],
            &[
                (
                    "on",
                    "<@7> changed the login notices from latest only to all.",
                ),
                ("off", "<@7> changed the login notices from all to off."),
                (
                    "latest",
                    "<@7> changed the login notices from off to latest only.",
                ),
            ],
        ),
    ];
    for (page, name, selected, choices, picks) in cases {
        let (mut core, now) = ready_core();
        open(&mut core, now);
        let shown = core.handle(click(&format!("area:{page}"), &[], "b1"), now);
        let id = format!("cfg:{PANEL}:set:{name}");
        let menu = panel_of(&shown)
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::Select(select @ Select::Choice { id: found, .. }) if *found == id => {
                    Some(select.clone())
                }
                _ => None,
            });
        assert_eq!(
            menu,
            Some(Select::Choice {
                id: id.clone(),
                placeholder: "Pick one".into(),
                options: choices
                    .iter()
                    .map(|&(label, value)| (label.into(), value.into()))
                    .collect(),
                selected: selected.into(),
            }),
            "{name}"
        );
        for (value, expected) in picks {
            let actions = core.handle(click(&format!("set:{name}"), &[value], "b2"), now);
            assert_eq!(audits(&actions), [*expected], "{name} {value}");
        }
    }
}
