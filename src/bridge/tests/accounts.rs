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
