use super::moderation::{officer_slash, press, refused};
use super::*;

#[test]
fn motd_and_slow_chat_run_as_guild_commands() {
    let cases = [
        (
            "motd add",
            vec!["Welcome badword"],
            "g motd add Welcome [censored]",
        ),
        ("motd set", vec!["2", "Be nice"], "g motd set 2 Be nice"),
        ("slow", vec![], "g slow"),
    ];
    for (command, arguments, sent) in cases {
        let (mut core, now) = connected_core_with(Settings {
            blocked_words: vec!["badword".into()],
            ..settings()
        });
        core.handle(Event::Connected(Side::Discord), now);
        let actions = core.handle(officer_slash(command, &arguments, "t1"), now);
        assert_eq!(
            sends(actions),
            [Action::SendInGame(sent.into())],
            "{command}"
        );
    }
}

#[test]
fn motd_set_needs_a_line_number() {
    let (mut core, now) = ready_core();
    let actions = core.handle(officer_slash("motd set", &["two", "Be nice"], "t1"), now);
    assert_eq!(
        actions[0],
        refused(
            "MOTD",
            "Write the line as a number, as /motd list shows it."
        )
    );
}

#[test]
fn clearing_the_motd_asks_first() {
    let (mut core, now) = ready_core();
    let asked = core.handle(officer_slash("motd clear", &[], "t1"), now);
    assert!(
        matches!(asked.as_slice(), [Action::Respond { response: Response::Buttons { embed, .. }, .. }] if embed.description == "Clear the MOTD? All its lines go away."),
        "{asked:?}"
    );
    assert_eq!(
        core.handle(press("confirm:600", "b1"), now),
        [
            Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(700).unwrap(),
                    token: "b1".into(),
                },
                response: Response::Update {
                    embed: answer("MOTD", "Clearing the MOTD…", YELLOW),
                },
            },
            Action::SendInGame("g motd clear".into()),
        ]
    );
}
