use super::link_message_form::form;
use super::next_rank_promotions::failed;
use super::player_links::{link, mojang, press};
use super::*;

pub(super) fn link_slash(user: u64, token: &str, arguments: &[&str]) -> Event {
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
pub(super) fn code_of(actions: &[Action]) -> String {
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
            interaction: interaction("t1"),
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
        [gc(
            "Steve is now linked to alice on Discord. Not yours? Use !unlink."
        )]
    );
}

// The lines in the game after the member with this username got a code from the events, and Steve
// types it.
fn steve_reads(username: &str, settings: Settings, events: Vec<Event>) -> Vec<Action> {
    let typed = format!("{}link ", settings.command_prefix());
    let (mut core, now) = settled_core_with((settings, knows_steve()));
    let mut given = Vec::new();
    for mut event in events {
        match &mut event {
            Event::SlashCommand(slash) => slash.author.username = username.into(),
            Event::Press(press) => press.username = username.into(),
            _ => {}
        }
        given = core.handle(event, now);
    }
    let shown = format!("{given:?}");
    let start = shown.find(&typed).expect("a code") + typed.len();
    let code = &shown[start..start + 6];
    let linked = core.handle(line(&format!("Guild > Steve: {typed}{code}")), now);
    sends_over_time(&mut core, linked, now)
}

#[test]
fn the_player_reads_the_username_of_whoever_got_the_code() {
    let without_key = settings().with_lookups(false);
    let steve = Fetch::Player(STEVE);
    let cases = [
        ("/link", settings(), vec![link_slash(7, "t1", &[""])], "!"),
        ("the hint", settings(), vec![press("link-code", 7)], "!"),
        (
            "the link message",
            without_key,
            vec![press("link-message:link", 7)],
            "!",
        ),
        (
            "the form",
            settings(),
            vec![form("Steve"), failed(&steve)],
            "!",
        ),
        (
            "another prefix",
            settings().with_command_prefix("+".into()),
            vec![link_slash(7, "t1", &[""])],
            "+",
        ),
    ];
    for (way, settings, events, prefix) in cases {
        let text =
            format!("Steve is now linked to alex_99 on Discord. Not yours? Use {prefix}unlink.");
        assert_eq!(
            steve_reads("alex_99", settings, events),
            [gc(&text)],
            "{way}"
        );
    }
}

#[test]
fn a_filtered_word_in_the_username_stays_out_of_the_game() {
    for (username, shown) in [("bad_99", "censored_99"), ("bad", "censored")] {
        let settings = settings().with_filtered_words(vec!["bad".into()]);
        let text = format!("Steve is now linked to {shown} on Discord. Not yours? Use !unlink.");
        assert_eq!(
            steve_reads(username, settings, vec![link_slash(7, "t1", &[""])]),
            [gc(&text)]
        );
    }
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
            interaction: interaction("t1"),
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
fn a_code_links_without_a_line_in_the_game_while_game_commands_are_off() {
    let off = settings().with_game_commands(false);
    let (mut core, now) = ready_core_with((off, knows_steve()));
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let text = format!("Guild > [VIP] Steve [Member]: !link {code}");
    let actions = core.handle(line(&text), now);
    assert!(
        actions.contains(&Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Link", "You are linked to Steve.", GREEN)
        }),
        "{actions:?}"
    );
    let saved = Action::Save(Part::Links(vec![link(7, "Steve")]));
    assert!(actions.contains(&saved), "{actions:?}");
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

#[test]
fn a_link_attempt_that_links_nothing_gets_no_line_while_game_commands_are_off() {
    for command in ["!link", "!link AAAAAA"] {
        let off = settings().with_game_commands(false);
        let (mut core, now) = ready_core_with((off, knows_steve()));
        let text = format!("Guild > [VIP] Steve [Member]: {command}");
        let actions = core.handle(line(&text), now);
        assert_eq!(sends_over_time(&mut core, actions, now), [], "{command}");
    }
}

#[test]
fn an_author_whom_mojang_cannot_name_hears_it_only_on_discord_while_game_commands_are_off() {
    let (mut core, now) = ready_core_with(settings().with_game_commands(false));
    let code = code_of(&core.handle(link_slash(7, "t1", &[""]), now));
    let text = format!("Guild > [VIP] Steve [Member]: !link {code}");
    core.handle(line(&text), now);
    let actions = core.handle(no_player("steve"), now);
    assert!(
        actions.contains(&Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Link", "No player is named Steve.", RED)
        }),
        "{actions:?}"
    );
    assert_eq!(sends_over_time(&mut core, actions, now), []);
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
    assert!(
        sends_over_time(&mut core, wrong, now).contains(&gc("That link code is wrong or expired.")),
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
    let found = core.handle(player_links::mojang("Alex"), later);
    assert!(
        sends_over_time(&mut core, found, later)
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
fn linking_never_shows_in_the_game() {
    let (mut core, now) = ready_core();
    let mut event = link_slash(7, "t1", &[""]);
    if let Event::SlashCommand(slash) = &mut event {
        slash.channel = GUILD_CHANNEL;
    }
    let actions = core.handle(event, now);
    assert_eq!(sends_over_time(&mut core, actions, now), []);
}

#[test]
fn a_link_attempt_without_a_code_or_from_discord_explains_the_way() {
    let (mut core, now) = ready_core();
    let actions = core.handle(discord("Alice", "!link"), now);
    assert!(
        actions.contains(&Action::Reply { channel: GUILD_CHANNEL, message: MESSAGE_ID, card: Card { buttons: vec![Button {
                id: "link-code".into(),
                label: "Get a link code",
                kind: ButtonKind::Grey,
                emoji: None,
                disabled: false,
            }], ..answer(
                "Link",
                "To link, run /link here, then type `!link <code>` in guild chat. Not in the guild? Run /link with your Minecraft name. It checks your Hypixel profile for your Discord name.",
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
    let press = Event::Press(Press {
        user: NonZeroU64::new(8).unwrap(),
        name: "Bob".into(),
        ..control_press(
            Interaction {
                id: NonZeroU64::new(700).unwrap(),
                token: "b1".into(),
            },
            "link-code",
        )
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
        player_names: super::player_links::directory_knows(&["PolarBlunk"]),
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
                    kind: ButtonKind::Grey,
                    emoji: None,
                    disabled: false,
                },
                Button {
                    id: "unlink".into(),
                    label: "Unlink",
                    kind: ButtonKind::Red,
                    emoji: None,
                    disabled: false,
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
    assert!(
        card_text(card).starts_with(
            "You're linked to PolarBlunk. To link another account instead, type `!link "
        )
    );
    assert!(card_text(card).ends_with("in guild chat within 10 minutes."));
}

#[test]
fn with_only_a_guild_key_the_hint_names_only_guild_chat() {
    let settings = settings().with_lookups(false).with_guild_key(true);
    let (mut core, now) = connected_core_with(settings);
    let reply = core.handle(link_slash(7, "t1", &[""]), now);
    assert!(
        matches!(
            reply.as_slice(),
            [Action::Respond { response: Response::Card(card) | Response::PrivateCard(card), .. }]
                if card_text(card).ends_with("to link your Minecraft account.")
        ),
        "{reply:?}"
    );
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
        player_names: super::player_links::directory_knows(&["Alex"]),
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
        answered[1..7],
        [
            Action::EditResponse {
                interaction: interaction("t9"),
                card: answer("Force link", text, GREEN)
            },
            Action::Save(Part::Links(vec![link(7, "Steve")])),
            Action::LogPlayer(player_logs::unlinked(7, player_logs::named(ALEX, "Alex"))),
            Action::LogPlayer(player_logs::unlinked(8, player_logs::named(STEVE, "Steve"))),
            Action::LogPlayer(player_logs::linked(7, player_logs::named(STEVE, "Steve"))),
            log_entry(
                "🔗",
                "Account linked",
                GREEN,
                Some(STEVE),
                &[
                    ("Player", "Steve"),
                    ("Member", "<@7>"),
                    ("Replaces", "Alex (<@7>), Steve (<@8>)"),
                    ("By", "<@3>")
                ],
                2
            ),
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
            interaction: interaction("t9"),
            card: answer("Force link", "<@7> is linked to Steve.", GREEN)
        },
        "{actions:?}"
    );
}

// The kept server names itself, so the sync after a link needs no guild channel.
#[test]
fn a_new_link_syncs_on_the_bridge_server_without_a_guild_channel() {
    let settings = settings()
        .with_guild_channel(None)
        .with_verified_role(NonZeroU64::new(31));
    let kept = Kept {
        bridge_server: Some(SERVER),
        ..knows_steve()
    };
    let (mut core, now) = connected_core_with((settings, kept));
    let linked = core.handle(forcelink(3, &[ADMIN_ROLE], "7", "Steve"), now);
    let synced: Vec<_> = (linked.iter())
        .filter_map(|action| match action {
            Action::SyncRoles(MemberSync { server, member, .. }) => Some((*server, member.get())),
            _ => None,
        })
        .collect();
    assert_eq!(synced, [(Some(SERVER), 7)]);
}
