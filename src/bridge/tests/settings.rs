use super::panel::{PANEL, member_press, open, panel_of, panel_press, text};
use super::setting_entries::audits;
use super::*;

fn panel_button(id: &str, label: &str, style: Style) -> PanelButton {
    PanelButton {
        id: format!("cfg:{PANEL}:{id}"),
        label: label.into(),
        style,
        disabled: false,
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
    core.handle(panel_press("area:joining", &[], "b0"), now);
    let asked = core.handle(panel_press("reset:joining", &[], "b1"), now);
    assert_eq!(audits(&asked), Vec::<String>::new());
    assert_eq!(
        last_blocks(&asked, 2),
        [
            Block::Text("Reset all settings on this page?".into()),
            Block::Buttons(vec![
                panel_button("confirm_reset:joining", "Reset", Style::Danger),
                panel_button("cancel_question:joining", "Cancel", Style::Secondary),
            ]),
        ]
    );
    let actions = core.handle(panel_press("confirm_reset:joining", &[], "b2"), now);
    assert_eq!(
        audits(&actions),
        [
            "Auto-accept · Members › Joining\n**Before** · on\n**After** · off",
            "Welcome message · Members › Joining\n**Before** · on\n**After** · off",
            "Welcome template · Members › Joining\n**Before** · `Hi {player}`\n**After** · `Welcome to the guild, {player}!`",
        ]
    );
}

#[test]
fn cancel_returns_the_reset_row_and_changes_nothing() {
    let (mut core, now) = ready_core_with(joining_changed());
    open(&mut core, now);
    core.handle(panel_press("area:joining", &[], "b0"), now);
    core.handle(panel_press("reset:joining", &[], "b1"), now);
    let cancelled = core.handle(panel_press("cancel_question:joining", &[], "b2"), now);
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
    // A setting that needs a switch shows only while the switch is on, and a setting of the chat
    // look only under the looks that it applies to.
    let looks = [
        (ChatLook::Card, PlayerPost::Text),
        (ChatLook::AsPlayer, PlayerPost::Card),
    ];
    let mut cores: Vec<(Core, Instant)> = looks
        .into_iter()
        .map(|(look, post)| {
            ready_core_with(
                settings()
                    .with_auto_accept(true)
                    .with_welcome(true)
                    .with_sync_nicknames(true)
                    .with_auto_ranks(true)
                    .with_coleweight(true)
                    .with_chips(true)
                    .with_chat_look(look)
                    .with_player_post(post)
                    .with_sources(
                        KEYS.into_iter()
                            .map(|key| (key, Source::Env { var: var(key) }))
                            .collect(),
                    ),
            )
        })
        .collect();
    let pages = [
        (Key::GuildChannel, "channels"),
        (Key::OfficerChannel, "channels"),
        (Key::LogChannel, "channels"),
        (Key::AlertRole, "bridge_topic"),
        (Key::OfficerRoles, "access"),
        (Key::AdminRoles, "access"),
        (Key::KickLimit, "limits"),
        (Key::MuteLimit, "limits"),
        (Key::BanLimit, "limits"),
        (Key::KickApproval, "limits"),
        (Key::BanApproval, "limits"),
        (Key::DemoteApproval, "limits"),
        (Key::VerifiedRole, "roles"),
        (Key::LinkChannel, "roles"),
        (Key::GuildMemberRoles, "roles"),
        (Key::JoinRoles, "roles"),
        (Key::RankRoles, "rank_roles"),
        (Key::SyncNicknames, "nicknames"),
        (Key::NicknameExemptRoles, "nicknames"),
        (Key::AutoLink, "roles"),
        (Key::Prefix, "commands"),
        (Key::GameCommands, "commands"),
        (Key::FunCommands, "commands"),
        (Key::EightBallAnswers, "commands"),
        (Key::AuctionPrices, "commands"),
        (Key::Networth, "commands"),
        (Key::Coleweight, "commands"),
        (Key::ColeweightLeaderboards, "commands"),
        (Key::Chips, "chips"),
        (Key::ChipsPerHour, "chips"),
        (Key::DailyChips, "chips"),
        (Key::ChatLook, "chat_look"),
        (Key::CardHead, "chat_look"),
        (Key::PlayerPost, "chat_look"),
        (Key::ChatTime, "chat_look"),
        (Key::ChatHypixelRank, "chat_look"),
        (Key::ChatGuildRank, "chat_look"),
        (Key::ChatColor, "chat_look"),
        (Key::LinkEncoder, "messages"),
        (Key::Reactions, "messages"),
        (Key::MinecraftNames, "messages"),
        (Key::OnlyLinked, "messages"),
        (Key::FilteredWords, "messages"),
        (Key::LoginNotices, "notifications"),
        (Key::HypixelStatus, "news"),
        (Key::SkyBlockUpdates, "news"),
        (Key::PatchNotes, "news"),
        (Key::NewMayor, "news"),
        (Key::ElectionOpens, "news"),
        (Key::FishingFestival, "news"),
        (Key::SpookyFestival, "news"),
        (Key::SeasonOfJerry, "news"),
        (Key::AutoAccept, "joining"),
        (Key::MinLevel, "joining"),
        (Key::MaxColeweightPlace, "joining"),
        (Key::WaitlistChannel, "joining"),
        (Key::Welcome, "joining"),
        (Key::WelcomeTemplate, "joining"),
        (Key::MaxInactivity, "members"),
        (Key::PurgeLastSeen, "purge"),
        (Key::PurgeExperience, "purge"),
        (Key::PurgeNewMembers, "purge"),
        (Key::ProtectedRanks, "purge"),
        (Key::AutoRanks, "auto_ranks"),
        (Key::DemoteLostPlace, "auto_ranks"),
    ];
    let listed: Vec<Key> = pages.iter().map(|(key, _)| *key).collect();
    assert!(
        KEYS.iter().all(|key| listed.contains(key)),
        "a key has no page here"
    );
    for (key, page) in pages {
        let shown: Vec<String> = cores
            .iter_mut()
            .map(|(core, now)| {
                let opened = core.handle(
                    member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
                    *now,
                );
                text(panel_of(&opened))
            })
            .collect();
        assert!(
            shown
                .iter()
                .any(|shown| shown.contains(&format!("Set by `{}`", var(key)))),
            "{key:?} on {page}: {shown:?}"
        );
    }
}

// A setting that only matters while a switch is on hides while the switch is off, whether the
// panel or a variable sets either one, and shows again on the redraw that turns the switch on.
#[test]
fn a_setting_hides_while_the_switch_that_it_needs_is_off() {
    let pairs = [(
        "joining",
        Key::Welcome,
        Key::WelcomeTemplate,
        "**↳ Welcome message",
    )];
    let from_variable = |key: Key| {
        let var = format!("HYBRIDGE__{}", key.name().to_uppercase());
        (key, Source::Env { var })
    };
    for (page, switch, setting, title) in pairs {
        let opened = |core: &mut Core, now: Instant| {
            let actions = core.handle(
                member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
                now,
            );
            text(panel_of(&actions))
        };
        for sources in [vec![], vec![from_variable(setting)]] {
            let (mut core, now) = ready_core_with(settings().with_sources(sources));
            let shown = opened(&mut core, now);
            assert!(!shown.contains(title), "{setting:?} on {page}: {shown}");
            let on = core.handle(
                panel_press(&format!("toggle:{}", switch.name()), &[], "b1"),
                now,
            );
            let shown = text(panel_of(&on));
            assert!(shown.contains(title), "{setting:?} on {page}: {shown}");
        }
        let (mut core, now) = ready_core_with(settings().with_sources(vec![from_variable(switch)]));
        let shown = opened(&mut core, now);
        assert!(!shown.contains(title), "{setting:?} on {page}: {shown}");
    }
}

// Each pick-one setting's menu, then each choice picked in turn with its name in the audit entry.
#[test]
fn each_choice_of_a_pick_one_setting_shows_its_label_and_its_name() {
    type Pairs = &'static [(&'static str, &'static str)];
    let cases: [(&str, &str, &str, Pairs, Pairs); 6] = [
        (
            "chat_look",
            "relay.chat_look",
            "card",
            &[("Card", "card"), ("As the player", "player")],
            &[
                (
                    "player",
                    "Chat look · Chat › Chat look\n**Before** · card\n**After** · as the player",
                ),
                (
                    "card",
                    "Chat look · Chat › Chat look\n**Before** · as the player\n**After** · card",
                ),
            ],
        ),
        (
            "chat_look",
            "relay.card_head",
            "small",
            &[
                ("No head", "off"),
                ("Small, before the name", "small"),
                ("Large, at the right", "large"),
            ],
            &[
                (
                    "large",
                    "Card head · Chat › Chat look\n**Before** · small\n**After** · large",
                ),
                (
                    "off",
                    "Card head · Chat › Chat look\n**Before** · large\n**After** · off",
                ),
                (
                    "small",
                    "Card head · Chat › Chat look\n**Before** · off\n**After** · small",
                ),
            ],
        ),
        (
            "chat_look",
            "relay.player_post",
            "text",
            &[("Text", "text"), ("Card", "card")],
            &[
                (
                    "card",
                    "Player message · Chat › Chat look\n**Before** · text\n**After** · card",
                ),
                (
                    "text",
                    "Player message · Chat › Chat look\n**Before** · card\n**After** · text",
                ),
            ],
        ),
        (
            "chat_look",
            "relay.chat_color",
            "rank",
            &[
                ("Hypixel rank's color", "rank"),
                ("Color of the + in MVP+ and MVP++", "plus"),
                ("Guild rank's color", "guild_rank"),
                ("No color", "none"),
            ],
            &[
                (
                    "plus",
                    "Chat color · Chat › Chat look\n**Before** · Hypixel rank\n**After** · + of MVP+",
                ),
                (
                    "guild_rank",
                    "Chat color · Chat › Chat look\n**Before** · + of MVP+\n**After** · guild rank",
                ),
                (
                    "none",
                    "Chat color · Chat › Chat look\n**Before** · guild rank\n**After** · none",
                ),
                (
                    "rank",
                    "Chat color · Chat › Chat look\n**Before** · none\n**After** · Hypixel rank",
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
                    "Link format · Chat › Messages\n**Before** · Pridge\n**After** · [link] and [image]",
                ),
                (
                    "pridge",
                    "Link format · Chat › Messages\n**Before** · [link] and [image]\n**After** · Pridge",
                ),
            ],
        ),
        (
            "notifications",
            "guild_notifications.logins",
            "grouped",
            &[
                ("All logins and logouts", "on"),
                ("Grouped in one post", "grouped"),
                ("Off", "off"),
            ],
            &[
                (
                    "on",
                    "Login notices · Chat › Guild notifications\n**Before** · grouped\n**After** · all",
                ),
                (
                    "off",
                    "Login notices · Chat › Guild notifications\n**Before** · all\n**After** · off",
                ),
                (
                    "grouped",
                    "Login notices · Chat › Guild notifications\n**Before** · off\n**After** · grouped",
                ),
            ],
        ),
    ];
    // The look under which each setting of the chat look shows.
    let start = |name: &str| match name {
        "relay.card_head" => settings().with_card_head(HeadSize::Small),
        "relay.player_post" => settings().with_chat_look(ChatLook::AsPlayer),
        _ => settings(),
    };
    for (page, name, selected, choices, picks) in cases {
        let (mut core, now) = ready_core_with(start(name));
        open(&mut core, now);
        let shown = core.handle(panel_press(&format!("area:{page}"), &[], "b1"), now);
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
            let actions = core.handle(panel_press(&format!("set:{name}"), &[value], "b2"), now);
            assert_eq!(audits(&actions), [*expected], "{name} {value}");
        }
    }
}

// A setting that belongs to a switch shows right under the switch's row, with ↳ before its title
// and the switch's name at the start of its line, whether the panel or a variable sets either one.
// A variable's setting shows its value in its title, so the welcome message's line leaves it out.
// The chat look is a menu that has a page of its own, so its settings' lines leave its name out.
#[test]
fn a_setting_that_belongs_to_a_switch_shows_under_it() {
    let welcome = "For welcome: `Welcome to the guild, {player}!`";
    let cases = [
        (
            "joining",
            Key::AutoAccept,
            Key::MinLevel,
            ("**Auto-accept", "**↳ Minimum level"),
            ["For auto-accept and the waitlist: only players at this SkyBlock level or higher."; 2],
        ),
        (
            "joining",
            Key::Welcome,
            Key::WelcomeTemplate,
            ("**Welcome", "**↳ Welcome message"),
            [welcome, "For welcome."],
        ),
        (
            "nicknames",
            Key::SyncNicknames,
            Key::NicknameExemptRoles,
            ("**Nickname sync", "**↳ Exceptions"),
            ["For nickname sync: members with these roles keep their own nickname."; 2],
        ),
        (
            "chat_look",
            Key::ChatLook,
            Key::CardHead,
            ("**Chat look", "**↳ Head"),
            ["The player's head on the card."; 2],
        ),
    ];
    let from_variable = |key: Key| {
        let var = format!("HYBRIDGE__{}", key.name().to_uppercase());
        (key, Source::Env { var })
    };
    let switched_on = settings()
        .with_auto_accept(true)
        .with_welcome(true)
        .with_sync_nicknames(true);
    for (page, switch, setting, (switch_title, title), [line, locked_line]) in cases {
        for (switch_locked, setting_locked) in
            [(false, false), (true, false), (false, true), (true, true)]
        {
            let sources = [(switch, switch_locked), (setting, setting_locked)]
                .into_iter()
                .filter(|(_, locked)| *locked)
                .map(|(key, _)| from_variable(key))
                .collect();
            let (mut core, now) = ready_core_with(switched_on.clone().with_sources(sources));
            let opened = core.handle(
                member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
                now,
            );
            let texts: Vec<&str> = panel_of(&opened)
                .blocks
                .iter()
                .map(|block| match block {
                    Block::Text(text) | Block::Section { text, .. } => text.as_str(),
                    _ => "",
                })
                .collect();
            let case = format!(
                "{setting:?}, switch locked {switch_locked}, setting locked {setting_locked}: {texts:#?}"
            );
            let row = texts
                .iter()
                .position(|text| text.starts_with(title))
                .unwrap_or_else(|| panic!("{case}"));
            // A pick-one switch has its menu between its text and the setting.
            let above = texts[..row].iter().rev().find(|text| !text.is_empty());
            assert!(above.unwrap().starts_with(switch_title), "{case}");
            let expected = if setting_locked { locked_line } else { line };
            assert_eq!(texts[row].lines().nth(1), Some(expected), "{case}");
        }
    }
}

// Nickname sync and auto-accept act as soon as they turn on, so the settings that limit them stay
// in view to be set before that.
#[test]
fn limits_show_while_their_switch_is_off() {
    for (page, title) in [
        ("nicknames", "**↳ Exceptions"),
        ("joining", "**↳ Minimum level"),
    ] {
        let (mut core, now) = ready_core_with(settings());
        let opened = core.handle(
            member_press(&format!("open:{page}"), &[], &[ADMIN_ROLE], false, "t1"),
            now,
        );
        assert!(text(panel_of(&opened)).contains(title), "{title} on {page}");
    }
}
