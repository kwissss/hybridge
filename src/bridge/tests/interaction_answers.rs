use super::panel::{member_press, panel_of, text};
use super::*;

// A panel message from an older build keeps controls whose names this build no longer has,
// such as a renamed setting or page. Such a control answers as a panel after a restart does.
#[test]
fn a_control_that_this_build_does_not_know_shows_the_closed_panel() {
    for control in [
        "cfg:900:set:relay.chat_style",
        "cfg:900:toggle:relay.gone",
        "cfg:900:gone_page:edit",
        "cfg:900:check_again:gone_page",
        "cfg:900:new_verb:chat_look",
        "cfg:not_a_panel:area:chat_look",
    ] {
        let (mut core, now) = ready_core();
        let actions = core.handle(
            member_press(control, &["card"], &[ADMIN_ROLE], false, "t2"),
            now,
        );
        assert_eq!(
            text(panel_of(&actions)),
            "### Settings panel closed\nNothing changed.",
            "{control}"
        );
    }
}

// Discord shows "This interaction failed" under a press that gets no answer within 3 seconds.
// A press or form that nothing answers ends the wait and leaves its message as it is.
#[test]
fn a_press_or_form_that_nothing_answers_leaves_its_message_as_it_is() {
    let interaction = Interaction {
        id: NonZeroU64::new(700).unwrap(),
        token: "b1".into(),
    };
    let press = Event::Press(Press {
        interaction: interaction.clone(),
        kind: PressKind::Control,
        control: "gone:1".into(),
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
    let form = Event::Press(Press {
        interaction: interaction.clone(),
        kind: PressKind::Form,
        control: "gone:1".into(),
        message: None,
        values: vec!["x".into()],
        bots: Vec::new(),
        user: NonZeroU64::new(8).unwrap(),
        name: "Bob".into(),
        avatar: String::new(),
        roles: Vec::new(),
        manager: false,
        server: Some(SERVER),
    });
    for event in [press, form] {
        let (mut core, now) = ready_core();
        assert_eq!(
            core.handle(event, now),
            [Action::Respond {
                interaction: interaction.clone(),
                response: Response::Unchanged,
            }]
        );
    }
}

pub(super) fn slash_with(channel: NonZeroU64, name: &str, arguments: &[&str]) -> Event {
    let mut event = slash_in(channel, name, None);
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = arguments.iter().map(|&argument| argument.into()).collect();
    }
    event
}

// A link code differs with each interaction token, so the row names it CODE.
fn without_code(mut action: Action) -> Action {
    if let Action::Respond {
        response: Response::PrivateCard(card),
        ..
    } = &mut action
        && let Some(start) = card.sections[0].find("!link ").map(|at| at + 6)
        && let Some(code) = card.sections[0].get(start..start + 6)
        && code
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
    {
        card.sections[0].replace_range(start..start + 6, "CODE");
    }
    action
}

// Each row is where a command on Discord only was asked, the lines that go into the game, and
// the answers on Discord. An answer that comes later defers a slash command or a press, and
// then edits it. Officers' queries and the link commands answer only the member.
#[test]
fn a_command_on_discord_only_answers_whoever_asked() {
    let kept = || Kept {
        links: vec![super::player_links::link(7, "Steve")],
        player_names: super::player_links::directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    };
    let deferred = |token: &str, ephemeral| Action::Respond {
        interaction: interaction(token),
        response: Response::Deferred { ephemeral },
    };
    let edited = |token: &str, card| Action::EditResponse {
        interaction: interaction(token),
        card,
    };
    let private = |token: &str, card| reply(token, card, true);
    let code_text = "You're linked to Steve. To link another account instead, type `!link CODE` in guild chat within 10 minutes.";
    let no_answer = |title| answer(title, "Hypixel did not answer.", YELLOW);
    let refused = |title| answer(title, "That is not a valid player name.", RED);
    let removed = || answer("Unlink", "The link to Steve is removed.", GREEN);
    let cases = [
        (
            "/guildinfo in the guild channel",
            vec![slash_in(GUILD_CHANNEL, "guildinfo", None)],
            vec!["g info"],
            vec![deferred("t1", false), edited("t1", no_answer("Guild Info"))],
        ),
        (
            "/guildinfo elsewhere",
            vec![slash_in(OTHER_CHANNEL, "guildinfo", None)],
            vec!["g info"],
            vec![deferred("t1", false), edited("t1", no_answer("Guild Info"))],
        ),
        (
            "/log, an officers' query",
            vec![slash_in(OTHER_CHANNEL, "log", None)],
            vec!["g log"],
            vec![deferred("t1", true), edited("t1", no_answer("Guild Log"))],
        ),
        (
            "/member with no player name",
            vec![slash_in(OTHER_CHANNEL, "member", Some("no such"))],
            vec![],
            vec![private("t1", refused("Guild Member"))],
        ),
        (
            "/link without a name",
            vec![slash_in(GUILD_CHANNEL, "link", None)],
            vec![],
            vec![private("t1", answer("Link", code_text, YELLOW))],
        ),
        (
            "the link code button",
            vec![super::player_links::press("link-code", 7)],
            vec![],
            vec![private("b1", answer("Link", code_text, YELLOW))],
        ),
        (
            "/link with a name that Mojang does not know",
            vec![
                slash_in(OTHER_CHANNEL, "link", Some("Nobody")),
                no_player("nobody"),
            ],
            vec![],
            vec![
                deferred("t1", true),
                edited("t1", answer("Link", "No player is named Nobody.", RED)),
            ],
        ),
        (
            "/link from guild chat without a code",
            vec![line("Guild > [VIP] Steve [Member]: !link")],
            vec!["gc Run /link on Discord to get a code, then type !link <code> here."],
            vec![],
        ),
        (
            "/unlink without a name",
            vec![slash_in(GUILD_CHANNEL, "unlink", None)],
            vec![],
            vec![private("t1", removed())],
        ),
        (
            "the unlink button",
            vec![super::player_links::press("unlink", 7)],
            vec![],
            vec![private("b1", removed())],
        ),
        (
            "/unlink with a name",
            vec![slash_in(OTHER_CHANNEL, "unlink", Some("Steve"))],
            vec![],
            vec![deferred("t1", true), edited("t1", removed())],
        ),
        (
            "!unlink from guild chat",
            vec![line("Guild > [VIP] Steve [Member]: !unlink")],
            vec!["gc Steve is no longer linked to Discord."],
            vec![],
        ),
        (
            "/forcelink",
            vec![slash_with(OTHER_CHANNEL, "forcelink", &["8", "Alex"])],
            vec![],
            vec![
                deferred("t1", true),
                edited("t1", answer("Force link", "<@8> is linked to Alex.", GREEN)),
            ],
        ),
        (
            "/forcelink with no player name",
            vec![slash_with(OTHER_CHANNEL, "forcelink", &["8", "no such"])],
            vec![],
            vec![private("t1", refused("Force link"))],
        ),
        (
            "/unban",
            vec![slash_in(GUILD_CHANNEL, "unban", Some("Steve"))],
            vec![],
            vec![
                deferred("t1", true),
                edited("t1", answer("Unban", "Steve is not banned.", RED)),
            ],
        ),
    ];
    for (label, events, lines, expected) in cases {
        let (mut core, now) = settled_core_with(kept());
        let mut actions = Vec::new();
        for event in events {
            actions.extend(core.handle(event, now));
        }
        for second in 1..=11 {
            actions.extend(core.handle(Event::Tick, now + Duration::from_secs(second)));
        }
        let (sent, others): (Vec<Action>, Vec<Action>) = actions
            .into_iter()
            .partition(|action| matches!(action, Action::SendInGame(_)));
        let lines: Vec<Action> = lines
            .into_iter()
            .map(|text| Action::SendInGame(text.into()))
            .collect();
        assert_eq!(sent, lines, "{label}");
        let answers: Vec<Action> = others
            .into_iter()
            .filter(|action| {
                matches!(
                    action,
                    Action::Respond { .. } | Action::EditResponse { .. } | Action::Reply { .. }
                )
            })
            .map(without_code)
            .collect();
        assert_eq!(answers, expected, "{label}");
    }
}
