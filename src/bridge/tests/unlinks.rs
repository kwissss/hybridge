use super::accounts::unlink_slash;
use super::auto_links::link;
use super::*;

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
            Action::LogPlayer(player_logs::unlinked(7, player_logs::named(STEVE, "Steve"))),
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
                interaction: interaction("t9"),
                card: answer("Unlink", "The link to Alex is removed.", GREEN)
            },
            Action::Save(Part::Links(vec![link(7, "Steve")])),
            refused("Alex", 8),
            Action::LogPlayer(player_logs::unlinked(8, player_logs::named(ALEX, "Alex"))),
        ]
    );
}

#[test]
fn the_unlink_button_removes_only_the_pressers_link() {
    let settings = Kept {
        links: vec![link(9, "PolarBlunk"), link(8, "Alex")],
        ..Kept::default()
    };
    let (mut core, now) = connected_core_with(settings);
    let press = Event::Press(Press {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: "b1".into(),
        },
        kind: PressKind::Control,
        control: "unlink".into(),
        message: None,
        values: Vec::new(),
        bots: Vec::new(),
        user: NonZeroU64::new(8).unwrap(),
        name: "Bob".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    });
    let actions = core.handle(press, now);
    assert!(actions.contains(&Action::Save(Part::Links(vec![link(9, "PolarBlunk")]))));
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

// Only a line from the game proves who owns the account, so the prefix on Discord unlinks
// nothing, and the message only goes to the game.
#[test]
fn unlink_with_the_prefix_on_discord_gets_the_link_hint() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(9, "Steve")],
        player_names: super::auto_links::directory_knows(&["Steve"]),
        ..Kept::default()
    });
    let actions = core.handle(discord("Alice", "!unlink"), now);
    let button = |id: &str, label, danger| Button {
        id: id.into(),
        label,
        danger,
        emoji: None,
        disabled: false,
    };
    let hint = Card {
        buttons: vec![
            button("link-code", "Link another account", false),
            button("unlink", "Unlink", true),
        ],
        ..answer(
            "Link",
            "You are linked to Steve. Run /link to link another account, or /unlink to remove the link.",
            GREEN,
        )
    };
    assert_eq!(
        actions,
        [
            Action::Reply {
                channel: GUILD_CHANNEL,
                message: MESSAGE_ID,
                card: hint
            },
            gc("Alice: !unlink")
        ]
    );
}
