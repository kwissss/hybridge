use super::auto_links::{STEVE, link, mojang};
use super::*;

fn link_slash(user: u64, token: &str, arguments: &[&str]) -> Event {
    let mut event = slash("link", user, token);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = arguments.iter().map(|&argument| argument.into()).collect();
    }
    event
}

pub(super) fn unlink_slash(user: u64, player: &str, roles: &[u64]) -> Event {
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
            response: Response::PrivateCard(card),
            ..
        },
    ] = actions
    else {
        panic!("{actions:?}");
    };
    let start = card_text(card)
        .find("!link ")
        .expect("the reply names the command")
        + 6;
    card_text(card)[start..start + 6].to_string()
}

#[test]
fn a_code_in_guild_chat_links_the_accounts() {
    let (mut core, now) = ready_core();
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let mut actions = core.handle(
        line(&format!(
            "Guild > [VIP] Steve [Member]: !link {}",
            code.to_lowercase()
        )),
        now + Duration::from_secs(5),
    );
    actions.extend(core.handle(mojang("Steve"), now + Duration::from_secs(5)));
    assert!(
        actions.contains(&Action::EditResponse {
            token: "t1".into(),
            card: answer("Link", "You are linked to Steve.", GREEN)
        }),
        "{actions:?}"
    );
    let saved = Action::Save(Part::Links(vec![Link {
        discord: NonZeroU64::new(7).unwrap(),
        uuid: STEVE,
    }]));
    assert!(actions.contains(&saved), "{actions:?}");
    assert_eq!(
        sends_over_time(&mut core, actions, now + Duration::from_secs(5)),
        [gc("Steve is now linked to Discord.")]
    );
}

#[test]
fn a_code_from_an_author_whom_mojang_cannot_name_answers_the_member_so() {
    let (mut core, now) = ready_core();
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    core.handle(
        line(&format!("Guild > [VIP] Steve [Member]: !link {code}")),
        now,
    );
    let later = now + Duration::from_secs(5);
    let actions = core.handle(no_player("steve"), later);
    assert!(
        actions.contains(&Action::EditResponse {
            token: "t1".into(),
            card: answer("Link", "No player is named Steve.", RED)
        }),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [gc("No player is named Steve.")]
    );
}

#[test]
fn a_wrong_old_or_discord_written_code_links_nothing() {
    let (mut core, now) = ready_core_with(knows_steve());
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    // Only the game proves who owns the Minecraft account.
    let from_discord = core.handle(discord("Alice", &format!("!link {code}")), now);
    assert!(
        !from_discord
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Links(_))))
    );
    let wrong = core.handle(line("Guild > [VIP] Steve [Member]: !link AAAAAA"), now);
    assert!(
        !wrong
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Links(_))))
    );
    let later = now + Duration::from_secs(600);
    let expired = core.handle(
        line(&format!("Guild > [VIP] Alex [Member]: !link {code}")),
        later,
    );
    assert!(
        !expired
            .iter()
            .any(|action| matches!(action, Action::Save(Part::Links(_))))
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
    core.handle(mojang("Steve"), now);
    let second = code_of(&core.handle(link_slash(8, "t2", &[""]), now));
    let actions = core.handle(
        line(&format!("Guild > [VIP] Steve [Member]: !link {second}")),
        now + Duration::from_secs(20),
    );
    assert!(actions.contains(&Action::Save(Part::Links(vec![link(8, "Steve")]))));
}

#[test]
fn members_unlink_themselves_and_admins_anyone() {
    let settings = || Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        player_names: super::auto_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    };
    let removed = |player: &str| Action::Respond {
        interaction: interaction("t9"),
        response: Response::PrivateCard(answer(
            "Unlink",
            &format!("The link to {player} is removed."),
            GREEN,
        )),
    };
    // Auto-link does not make a removed link again.
    let refused = |player: &str, member: u64| {
        Action::Save(Part::LinkRefusals(vec![Refusal {
            uuid: super::auto_links::uuid_for(player),
            member: NonZeroU64::new(member).unwrap(),
            named: None,
        }]))
    };
    let (mut core, now) = connected_core_with(settings());
    assert_eq!(
        core.handle(unlink_slash(7, "", &[]), now),
        [
            removed("Steve"),
            Action::Save(Part::Links(vec![link(8, "Alex")])),
            refused("Steve", 7),
        ]
    );
    let (mut core, now) = connected_core_with(settings());
    assert_eq!(
        core.handle(unlink_slash(7, "Alex", &[]), now),
        [Action::Respond {
            interaction: interaction("t9"),
            response: Response::PrivateCard(answer(
                "Unlink",
                "Only admins can unlink another member.",
                RED
            )),
        }]
    );
    // A player name goes through the player directory, so the reply is deferred.
    assert_eq!(
        core.handle(unlink_slash(9, "alex", &[ADMIN_ROLE]), now),
        [
            Action::Respond {
                interaction: interaction("t9"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::EditResponse {
                token: "t9".into(),
                card: answer("Unlink", "The link to Alex is removed.", GREEN)
            },
            Action::Save(Part::Links(vec![link(7, "Steve")])),
            refused("Alex", 8),
        ]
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
const POLARBLUNK: PlayerUuid = player_uuid("02dc5178f7ec425484011a57a7442a2f");

fn profile_link(username: &str) -> Event {
    let mut event = link_slash(7, "t1", &["PolarBlunk"]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.author.username = username.into();
    }
    event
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
            Action::Fetch(Fetch::UuidOfName("polarblunk".into())),
        ]
    );
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        )),
        [Action::Fetch(Fetch::Player(POLARBLUNK))]
    );
    assert_eq!(
        core.handle(fetched(Fetch::Player(POLARBLUNK), HYPIXEL_PLAYER), now),
        [
            Action::EditResponse {
                token: "t1".into(),
                card: answer("Link", "You are linked to PolarBlunk.", GREEN)
            },
            Action::Save(Part::Links(vec![link(7, "PolarBlunk")])),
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
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now,
        );
        assert_eq!(
            core.handle(fetched(Fetch::Player(POLARBLUNK), body), now),
            [Action::EditResponse {
                token: "t1".into(),
                card: answer("Link", text, RED)
            }],
            "{text}"
        );
    }
    let (mut core, now) = connected_core_with(settings().with_lookups(false));
    let actions = core.handle(profile_link("kwis."), now);
    assert!(
        matches!(actions.as_slice(), [Action::Respond { response: Response::Card(card) | Response::PrivateCard(card), .. }] if card_text(card).starts_with("Linking through the Hypixel profile needs the Hypixel API key.")),
        "{actions:?}"
    );
}

#[test]
fn a_link_attempt_without_a_code_or_from_discord_explains_the_way() {
    let (mut core, now) = ready_core();
    let actions = core.handle(discord("Alice", "!link"), now);
    assert!(
        actions.contains(&Action::Reply { channel: GUILD_CHANNEL, message: MESSAGE_ID, card: Card { buttons: vec![Button {
                id: "link-code".into(),
                label: "Get a link code",
                danger: false,
            }], ..answer(
                "Link",
                "To link, run /link here on Discord. It gives a code that you type as `!link <code>` in guild chat in the game. Not in the guild? Run /link with your Minecraft name instead. It checks the Discord name on your Hypixel profile.",
                YELLOW
            ) } }),
        "{actions:?}"
    );
    let (mut core, now) = ready_core_with(knows_steve());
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
    core.handle(
        line(&format!("Guild > [VIP] Alex [Member]: !link {code}")),
        now,
    );
    let actions = core.handle(mojang("Alex"), now);
    assert!(actions.contains(&Action::Save(Part::Links(vec![link(8, "Alex")]))));
}

#[test]
fn a_linked_member_hears_about_their_link() {
    let settings = Kept {
        links: vec![link(9, "PolarBlunk")],
        player_names: super::auto_links::directory_knows(&["PolarBlunk"]),
        ..Kept::default()
    };
    let (mut core, now) = connected_core_with(settings);
    core.handle(Event::Connected(Side::Discord), now);
    let actions = core.handle(discord("Alice", "!link"), now);
    assert!(
        actions.contains(&Action::Reply { channel: GUILD_CHANNEL, message: MESSAGE_ID, card: Card { buttons: vec![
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
            ], ..answer(
                "Link",
                "You are linked to PolarBlunk. Run /link to link another account, or /unlink to remove the link.",
                GREEN
            ) } }),
        "{actions:?}"
    );
    let reply = core.handle(link_slash(9, "t1", &[""]), now);
    let [
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    assert!(card_text(card).starts_with("You are linked to PolarBlunk. Type `!link "));
    assert!(card_text(card).ends_with("to link another account instead."));
}

#[test]
fn the_unlink_button_removes_only_the_pressers_link() {
    let settings = Kept {
        links: vec![link(9, "PolarBlunk"), link(8, "Alex")],
        ..Kept::default()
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
    assert!(actions.contains(&Action::Save(Part::Links(vec![link(9, "PolarBlunk")]))));
}

#[test]
fn without_an_api_key_the_hint_names_only_guild_chat() {
    let (mut core, now) = connected_core_with(settings().with_lookups(false));
    let reply = core.handle(link_slash(7, "t1", &[""]), now);
    let [
        Action::Respond {
            response: Response::Card(card) | Response::PrivateCard(card),
            ..
        },
    ] = reply.as_slice()
    else {
        panic!("{reply:?}");
    };
    assert!(
        card_text(card).ends_with("to link your Minecraft account."),
        "{}",
        card_text(card)
    );
}

pub(super) fn forcelink(user: u64, roles: &[u64], member: &str, player: &str) -> Event {
    let mut event = slash_with_roles("forcelink", user, "t9", roles);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![member.into(), player.into()];
    }
    event
}

#[test]
fn an_admin_force_links_and_replaces_both_old_links() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Alex"), link(8, "Steve")],
        player_names: super::auto_links::directory_knows(&["Alex"]),
        ..Kept::default()
    });
    let text = "<@7> is linked to Steve. It replaces their link to Alex. It replaces the link of <@8> to Steve.";
    assert_eq!(
        core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now),
        [
            Action::Respond {
                interaction: interaction("t9"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
    let answered = core.handle(mojang("Steve"), now);
    assert_eq!(
        answered[1..4],
        [
            Action::EditResponse {
                token: "t9".into(),
                card: answer("Force link", text, GREEN)
            },
            Action::Save(Part::Links(vec![link(7, "Steve")])),
            audited(titled(
                "Force link",
                "",
                GREEN,
                &[
                    ("Member", "<@3>"),
                    ("Command", "/forcelink <@7> Steve"),
                    ("Reply", text)
                ]
            )),
        ]
    );
}

#[test]
fn only_admins_force_link_and_only_valid_names() {
    let cases = [
        (
            "an officer",
            forcelink(3, &[OFFICER_ROLE], "7", "Steve"),
            answer("Not allowed", "Only admins can use /forcelink.", RED),
        ),
        (
            "a bad name",
            forcelink(3, &[ADMIN_ROLE], "7", "no spaces"),
            answer("Force link", "That is not a valid player name.", RED),
        ),
    ];
    for (name, event, card) in cases {
        let (mut core, now) = connected_core();
        assert_eq!(core.handle(event, now), [reply("t9", card, true)], "{name}");
    }
}

#[test]
fn force_linking_the_same_player_in_other_case_replaces_nothing() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Steve")],
        ..Kept::default()
    });
    core.handle(forcelink(3, &[ADMIN_ROLE], "7", "steve"), now);
    let actions = core.handle(mojang("Steve"), now);
    assert_eq!(
        actions[1],
        Action::EditResponse {
            token: "t9".into(),
            card: answer("Force link", "<@7> is linked to Steve.", GREEN)
        },
        "{actions:?}"
    );
}

#[test]
fn unlink_in_the_game_removes_the_senders_link() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Steve"), link(8, "Alex")],
        player_names: super::auto_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    });
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !unlink"), now);
    assert!(
        actions.contains(&Action::Save(Part::Links(vec![link(8, "Alex")]))),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Steve is no longer linked to Discord.")]
    );
}

// The link goes by UUID, so a sender whom the directory does not know waits for Mojang.
#[test]
fn unlink_in_the_game_waits_for_the_senders_uuid() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(7, "Steve")],
        ..Kept::default()
    });
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !unlink"), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    let actions = core.handle(super::auto_links::mojang("Steve"), now);
    assert!(
        actions.contains(&Action::Save(Part::Links(Vec::new()))),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [gc("Steve is no longer linked to Discord.")]
    );
}
