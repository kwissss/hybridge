use super::moderation::{audit, officer_slash, press, result, slash_interaction};
use super::*;

// From research of Hypixel's join request, not captured.
const REQUEST: &str = "-----------------------------------------------------\n[VIP] Steve has requested to join the Guild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";
const JOINED: &str = "[VIP] Steve joined the guild!";

fn request_post(channel: NonZeroU64) -> Action {
    Action::PostButtons {
        channel,
        embed: Embed {
            author: Some("Steve wants to join the guild".into()),
            icon_url: Some("https://mc-heads.net/avatar/Steve".into()),
            color: YELLOW,
            description: String::new(),
            fields: Vec::new(),
        },
        buttons: vec![Button {
            id: "join-accept:Steve".into(),
            label: "Accept",
            danger: false,
        }],
    }
}

#[test]
fn a_join_request_goes_to_the_officers_with_an_accept_button() {
    let cases = [
        (
            "officer channel",
            Some(OFFICER_CHANNEL),
            Some(ADMIN_CHANNEL),
            vec![request_post(OFFICER_CHANNEL)],
        ),
        (
            "admin channel",
            None,
            Some(ADMIN_CHANNEL),
            vec![request_post(ADMIN_CHANNEL)],
        ),
        ("nowhere", None, None, vec![]),
    ];
    for (label, officer_channel, admin_channel, expected) in cases {
        let mut core = Core::new(Settings {
            officer_channel,
            admin_channel,
            ..settings()
        });
        assert_eq!(
            core.handle(line(REQUEST), Instant::now()),
            expected,
            "{label}"
        );
    }
    let mut core = Core::new(settings());
    let chat = "Guild > [VIP] Alex [Member]: Steve has requested to join the Guild!";
    assert!(
        !core
            .handle(line(chat), Instant::now())
            .iter()
            .any(|action| matches!(action, Action::PostButtons { .. })),
        "a chat line is no join request"
    );
}

#[test]
fn an_officer_accepts_a_join_request_with_the_button() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(press("join-accept:Steve", "b1"), now),
        [
            Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(700).unwrap(),
                    token: "b1".into(),
                },
                response: Response::Update {
                    embed: answer("Accept", "Alice accepts Steve…", YELLOW),
                },
            },
            Action::SendInGame("g accept Steve".into()),
        ]
    );
    assert_eq!(
        core.handle(line(JOINED), now),
        [
            result("b1", "Accept", JOINED, GREEN),
            audit("Accept", "/accept Steve", JOINED, GREEN),
            embeds_to(GUILD_CHANNEL, vec![activity(JOINED, "Steve", GREEN)]),
        ]
    );
}

#[test]
fn only_officers_can_accept() {
    let (mut core, now) = ready_core();
    let mut attempt = press("join-accept:Steve", "b1");
    if let Event::ButtonPress(press) = &mut attempt {
        press.roles.clear();
    }
    let text = "Only officers can accept join requests.";
    assert_eq!(
        core.handle(attempt, now),
        [
            Action::Respond {
                interaction: Interaction {
                    id: NonZeroU64::new(700).unwrap(),
                    token: "b1".into(),
                },
                response: Response::Embed {
                    embed: answer("Accept", text, RED),
                    ephemeral: true,
                },
            },
            audit("Accept", "/accept Steve", text, RED),
        ]
    );
}

#[test]
fn accept_also_works_as_a_slash_command() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(officer_slash("accept", &["Steve"], "t1"), now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::SendInGame("g accept Steve".into()),
        ]
    );
}

#[test]
fn accepting_without_a_request_says_who_has_none() {
    let (mut core, now) = ready_core();
    core.handle(officer_slash("accept", &["KRISTIAAAAAAAAAN"], "t1"), now);
    // Captured from Hypixel, which reads the command as accepting an invitation.
    let reply = "KRISTIAAAAAAAAAN has no request to join the guild. Hypixel: Already in a guild!";
    assert_eq!(
        core.handle(line("Already in a guild!"), now),
        [
            result("t1", "Accept", reply, RED),
            audit("Accept", "/accept KRISTIAAAAAAAAAN", reply, RED),
        ]
    );
}
