use super::*;

fn link_slash(user: u64, token: &str, arguments: &[&str]) -> Event {
    let mut event = slash("link", user, token);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = arguments.iter().map(|&argument| argument.into()).collect();
    }
    event
}

fn unlink_slash(user: u64, player: &str, roles: &[u64]) -> Event {
    let mut event = slash_with_roles("unlink", user, "t9", roles);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![player.into()];
    }
    event
}

// The code is in the reply, as `!link ABC123`.
fn code_of(actions: &[Action]) -> String {
    let [
        Action::Respond {
            response: Response::Embed { embed, ephemeral },
            ..
        },
    ] = actions
    else {
        panic!("{actions:?}");
    };
    assert!(ephemeral);
    let start = embed
        .description
        .find("!link ")
        .expect("the reply names the command")
        + 6;
    embed.description[start..start + 6].to_string()
}

fn link(discord: u64, minecraft: &str) -> Link {
    Link {
        discord: NonZeroU64::new(discord).unwrap(),
        minecraft: minecraft.into(),
    }
}

#[test]
fn a_code_in_guild_chat_links_the_accounts() {
    let (mut core, now) = ready_core();
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let actions = core.handle(
        line(&format!(
            "Guild > [VIP] Steve [Member]: !link {}",
            code.to_lowercase()
        )),
        now + Duration::from_secs(5),
    );
    assert!(
        actions.contains(&Action::EditResponse {
            token: "t1".into(),
            embed: answer("Link", "You are linked to Steve.", GREEN),
        }),
        "{actions:?}"
    );
    assert!(actions.contains(&Action::SaveLinks(vec![link(7, "Steve")])));
    assert_eq!(
        sends_over_time(&mut core, actions, now + Duration::from_secs(5)),
        [gc("Steve is now linked to Discord.")]
    );
}

#[test]
fn a_wrong_old_or_discord_written_code_links_nothing() {
    let (mut core, now) = ready_core();
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    // Only the game proves who owns the Minecraft account.
    let from_discord = core.handle(discord("Alice", &format!("!link {code}")), now);
    assert!(
        !from_discord
            .iter()
            .any(|action| matches!(action, Action::SaveLinks(_)))
    );
    let wrong = core.handle(line("Guild > [VIP] Steve [Member]: !link AAAAAA"), now);
    assert!(
        !wrong
            .iter()
            .any(|action| matches!(action, Action::SaveLinks(_)))
    );
    let later = now + Duration::from_secs(600);
    let expired = core.handle(
        line(&format!("Guild > [VIP] Alex [Member]: !link {code}")),
        later,
    );
    assert!(
        !expired
            .iter()
            .any(|action| matches!(action, Action::SaveLinks(_)))
    );
    assert!(
        sends_over_time(&mut core, expired, later)
            .contains(&gc("That link code is wrong or expired.")),
    );
}

#[test]
fn one_minecraft_account_has_one_discord_member() {
    let (mut core, now) = ready_core();
    let first = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    core.handle(
        line(&format!("Guild > [VIP] Steve [Member]: !link {first}")),
        now,
    );
    let second = code_of(&core.handle(link_slash(8, "t2", &[""]), now));
    let actions = core.handle(
        line(&format!("Guild > [VIP] Steve [Member]: !link {second}")),
        now + Duration::from_secs(20),
    );
    assert!(actions.contains(&Action::SaveLinks(vec![link(8, "Steve")])));
}

#[test]
fn members_unlink_themselves_and_operators_anyone() {
    let settings = || Settings {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        ..super::settings()
    };
    let removed = |player: &str| Action::Respond {
        interaction: interaction("t9"),
        response: Response::Embed {
            embed: answer(
                "Unlink",
                &format!("The link to {player} is removed."),
                GREEN,
            ),
            ephemeral: true,
        },
    };
    let (mut core, now) = connected_core_with(settings());
    assert_eq!(
        core.handle(unlink_slash(7, "", &[]), now),
        [removed("Steve"), Action::SaveLinks(vec![link(8, "Alex")])]
    );
    let (mut core, now) = connected_core_with(settings());
    assert_eq!(
        core.handle(unlink_slash(7, "Alex", &[]), now),
        [Action::Respond {
            interaction: interaction("t9"),
            response: Response::Embed {
                embed: answer("Unlink", "Only operators can unlink another member.", RED),
                ephemeral: true,
            },
        }]
    );
    assert_eq!(
        core.handle(unlink_slash(9, "alex", &[OPERATOR_ROLE]), now),
        [removed("Alex"), Action::SaveLinks(vec![link(7, "Steve")])]
    );
}

#[test]
fn linking_never_shows_in_the_game() {
    let (mut core, now) = ready_core();
    let mut event = link_slash(7, "t1", &[""]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.channel = GUILD_CHANNEL;
    }
    let actions = core.handle(event, now);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

// Recorded from Hypixel's player endpoint on 2026-11-29, trimmed to the social media links.
const HYPIXEL_PLAYER: &str = include_str!("fixtures/hypixel_player_polarblunk.json");
const MOJANG_POLARBLUNK: &str = include_str!("fixtures/mojang_polarblunk.json");
const POLARBLUNK: &str = "02dc5178f7ec425484011a57a7442a2f";

fn profile_link(username: &str) -> Event {
    let mut event = link_slash(7, "t1", &["PolarBlunk"]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.author.username = username.into();
    }
    event
}

fn fetched(fetch: Fetch, body: &str) -> Event {
    Event::Fetched(Fetched {
        fetch,
        result: Ok(ApiResponse {
            status: 200,
            body: body.into(),
            rate_limit: None,
        }),
    })
}

#[test]
fn the_hypixel_profile_links_when_it_names_the_member() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(profile_link("Kwis."), now),
        [
            Action::Respond {
                interaction: interaction("t1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::Fetch(Fetch::Uuid("polarblunk".into())),
        ]
    );
    assert_eq!(
        core.handle(
            fetched(Fetch::Uuid("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        ),
        [Action::Fetch(Fetch::Player(POLARBLUNK.into()))]
    );
    assert_eq!(
        core.handle(
            fetched(Fetch::Player(POLARBLUNK.into()), HYPIXEL_PLAYER),
            now
        ),
        [
            Action::EditResponse {
                token: "t1".into(),
                embed: answer("Link", "You are linked to PolarBlunk.", GREEN),
            },
            Action::SaveLinks(vec![link(7, "PolarBlunk")]),
        ]
    );
}

#[test]
fn the_hypixel_profile_refuses_another_or_no_discord_account() {
    let none = r#"{"success":true,"player":{"socialMedia":{"links":{}}}}"#;
    let cases = [
        (
            HYPIXEL_PLAYER,
            "PolarBlunk's Hypixel profile names another Discord account.",
        ),
        (
            none,
            "PolarBlunk's Hypixel profile names no Discord account. Set it in the game in the profile menu under Social Media, then try again.",
        ),
    ];
    for (body, text) in cases {
        let (mut core, now) = ready_core();
        core.handle(profile_link("alice"), now);
        core.handle(
            fetched(Fetch::Uuid("polarblunk".into()), MOJANG_POLARBLUNK),
            now,
        );
        assert_eq!(
            core.handle(fetched(Fetch::Player(POLARBLUNK.into()), body), now),
            [Action::EditResponse {
                token: "t1".into(),
                embed: answer("Link", text, RED),
            }],
            "{text}"
        );
    }
    let (mut core, now) = connected_core_with(Settings {
        lookups: false,
        ..settings()
    });
    let actions = core.handle(profile_link("kwis."), now);
    assert!(
        matches!(actions.as_slice(), [Action::Respond { response: Response::Embed { embed, .. }, .. }] if embed.description.starts_with("Linking through the Hypixel profile needs the Hypixel API key.")),
        "{actions:?}"
    );
}

#[test]
fn a_link_attempt_without_a_code_or_from_discord_explains_the_way() {
    let (mut core, now) = ready_core();
    let actions = core.handle(discord("Alice", "!link"), now);
    assert!(
        actions.contains(&Action::Reply {
            channel: GUILD_CHANNEL,
            message: MESSAGE_ID,
            embed: answer(
                "Link",
                "To link, run /link here on Discord. It gives a code that you type as `!link <code>` in guild chat in the game, or in a private message to the bridge account.",
                YELLOW
            ),
            buttons: vec![Button {
                id: "link-code".into(),
                label: "Get a link code",
                danger: false,
            }],
        }),
        "{actions:?}"
    );
    let (mut core, now) = ready_core();
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !link"), now);
    assert!(sends_over_time(&mut core, actions, now).contains(&gc(
        "Run /link on Discord to get a code, then type !link <code> here."
    )),);
}

#[test]
fn the_button_under_the_link_hint_gives_the_presser_a_code() {
    let (mut core, now) = ready_core();
    let press = Event::ButtonPress(ButtonPress {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        button: "link-code".into(),
        user: NonZeroU64::new(8).unwrap(),
        author: user("Bob"),
        roles: Vec::new(),
    });
    let code = code_of(&core.handle(press, now));
    let actions = core.handle(
        line(&format!("Guild > [VIP] Alex [Member]: !link {code}")),
        now,
    );
    assert!(actions.contains(&Action::SaveLinks(vec![link(8, "Alex")])));
}

#[test]
fn a_linked_member_hears_about_their_link() {
    let settings = Settings {
        links: vec![link(9, "PolarBlunk")],
        ..settings()
    };
    let (mut core, now) = connected_core_with(settings);
    core.handle(Event::Connected(Side::Discord), now);
    let actions = core.handle(discord("Alice", "!link"), now);
    assert!(
        actions.contains(&Action::Reply {
            channel: GUILD_CHANNEL,
            message: MESSAGE_ID,
            embed: answer(
                "Link",
                "You are linked to PolarBlunk. Run /link to link another account, or /unlink to remove the link.",
                GREEN
            ),
            buttons: vec![
                Button {
                    id: "link-code".into(),
                    label: "Link another account",
                    danger: false,
                },
                Button {
                    id: "unlink".into(),
                    label: "Unlink",
                    danger: true,
                },
            ],
        }),
        "{actions:?}"
    );
    let reply = core.handle(link_slash(9, "t1", &[""]), now);
    let [
        Action::Respond {
            response: Response::Embed { embed, .. },
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    assert!(
        embed
            .description
            .starts_with("You are linked to PolarBlunk. Type `!link ")
    );
    assert!(
        embed
            .description
            .ends_with("to link another account instead.")
    );
}

#[test]
fn the_unlink_button_removes_only_the_pressers_link() {
    let settings = Settings {
        links: vec![link(9, "PolarBlunk"), link(8, "Alex")],
        ..settings()
    };
    let (mut core, now) = connected_core_with(settings);
    let press = Event::ButtonPress(ButtonPress {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        button: "unlink".into(),
        user: NonZeroU64::new(8).unwrap(),
        author: user("Bob"),
        roles: Vec::new(),
    });
    let actions = core.handle(press, now);
    assert!(actions.contains(&Action::SaveLinks(vec![link(9, "PolarBlunk")])));
}

#[test]
fn a_private_message_links_a_player_outside_the_guild() {
    let (mut core, now) = ready_core();
    let reply = core.handle(link_slash(7, "t1", &[""]), now);
    let code = code_of(&reply);
    let [
        Action::Respond {
            response: Response::Embed { embed, .. },
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    assert!(
        embed.description.contains(&format!(
            "or privately with `/msg KRISTIAAAAAAAAAN !link {code}`"
        )),
        "{}",
        embed.description
    );
    // The format of Hypixel's private messages, not captured.
    let actions = core.handle(line(&format!("From [MVP+] Notch: !link {code}")), now);
    assert!(actions.contains(&Action::SaveLinks(vec![link(7, "Notch")])));
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [Action::SendInGame(
            "msg Notch Notch is now linked to Discord.".into()
        )]
    );
}

#[test]
fn other_private_messages_reach_no_one() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line("From [MVP+] Notch: hello there"), now);
    assert_eq!(actions, []);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
    let wrong = core.handle(line("From [MVP+] Notch: !link AAAAAA"), now);
    assert_eq!(
        sends_over_time(&mut core, wrong, now),
        [Action::SendInGame(
            "msg Notch That link code is wrong or expired.".into()
        )]
    );
}
