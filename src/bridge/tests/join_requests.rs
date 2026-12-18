use super::auto_links::{MOJANG_POLARBLUNK, POLARBLUNK, STEVE, directory_knows, link};
use super::moderation::{audit, officer_slash, press, result, slash_interaction};
use super::waitlist::{open_waitlist, state};
use super::*;

// From research of Hypixel's join request, not captured.
pub(super) const REQUEST: &str = "-----------------------------------------------------\n[VIP] Steve has requested to join the Guild!\nClick here to accept or type /guild accept Steve!\n-----------------------------------------------------";
pub(super) const JOINED: &str = "[VIP] Steve joined the guild!";

// Recorded from the Hypixel API on 2026-11-29: PolarBlunk's selected profile has 53923
// experience, so SkyBlock level 539.
pub(super) const HYPIXEL_POLARBLUNK: &str = include_str!("fixtures/hypixel_polarblunk.json");

// From research of Hypixel's join request, not captured.
pub(super) fn polarblunk_request() -> Event {
    line(&REQUEST.replace("[VIP] Steve", "[MVP+] PolarBlunk"))
}

pub(super) const NOT_LINKED: &str = "🔗 Not linked to a Discord account.";
pub(super) const NOT_BANNED: &str = "✅ Not banned.";

fn accept_button(player: &str) -> Button {
    Button {
        id: format!("join-accept:{player}"),
        label: "Accept",
        danger: false,
    }
}

// The card of a pending join request, with one fact on each line.
pub(super) fn request_card(player: &str, facts: &[&str], note: &str, accept: bool) -> Card {
    let mut sections = vec![
        format!("## 📨 Join request\n**{player}** wants to join the guild."),
        facts.join("\n"),
    ];
    if !note.is_empty() {
        sections.push(note.into());
    }
    Card {
        color: YELLOW,
        head: Some(player.into()),
        head_uuid: None,
        sections,
        buttons: if accept {
            vec![accept_button(player)]
        } else {
            vec![]
        },
    }
}

pub(super) fn request_post(player: &str, facts: &[&str], note: &str, accept: bool) -> Action {
    Action::PostJoinRequest {
        channel: OFFICER_CHANNEL,
        player: player.into(),
        card: request_card(player, facts, note, accept),
    }
}

// The player directory knows Steve, so his request needs no Mojang.
fn without_key() -> (Settings, Kept) {
    (
        Settings {
            lookups: false,
            ..settings()
        },
        Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
        },
    )
}

#[test]
fn a_join_request_goes_to_the_officers_with_an_accept_button() {
    let post = |channel| {
        let post = Action::PostJoinRequest {
            channel,
            player: "Steve".into(),
            card: request_card("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
        };
        known(post, STEVE)
    };
    let cases = [
        (
            "officer channel",
            Some(OFFICER_CHANNEL),
            Some(LOG_CHANNEL),
            vec![post(OFFICER_CHANNEL)],
        ),
        (
            "log channel",
            None,
            Some(LOG_CHANNEL),
            vec![post(LOG_CHANNEL)],
        ),
        ("nowhere", None, None, vec![]),
    ];
    for (label, officer_channel, log_channel, expected) in cases {
        let mut core = core_from({
            let (settings, kept) = without_key();
            (
                Settings {
                    officer_channel,
                    log_channel,
                    ..settings
                },
                kept,
            )
        });
        assert_eq!(
            core.handle(line(REQUEST), Instant::now()),
            expected,
            "{label}"
        );
    }
    let mut core = core_from(without_key());
    let chat = "Guild > [VIP] Alex [Member]: Steve has requested to join the Guild!";
    assert!(
        !core
            .handle(line(chat), Instant::now())
            .iter()
            .any(|action| matches!(action, Action::PostJoinRequest { .. })),
        "a chat line is no join request"
    );
}

#[test]
fn without_a_key_the_card_has_no_skyblock_level() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (
            Settings {
                lookups: false,
                ..settings
            },
            Kept {
                waitlist: state(&[9, 8], None),
                ..kept
            },
        )
    });
    let mut actions = core.handle(line(REQUEST), now);
    actions.retain(|action| *action != Action::SendInGame("g info".into()));
    assert_eq!(
        actions,
        [known(
            request_post(
                "Steve",
                &[
                    "🔗 Linked to <@8>.",
                    NOT_BANNED,
                    "⏳ Number 2 on the waitlist."
                ],
                "",
                true
            ),
            STEVE
        )]
    );
}

#[test]
fn with_a_key_the_card_shows_the_skyblock_level_from_one_lookup() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(9, "PolarBlunk")],
        ..Kept::default()
    });
    assert_eq!(
        core.handle(polarblunk_request(), now),
        [Action::Fetch(Fetch::Uuid("polarblunk".into()))]
    );
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::Uuid("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        )),
        [Action::Fetch(Fetch::Profiles(POLARBLUNK.into()))]
    );
    let profiles = fetched(Fetch::Profiles(POLARBLUNK.into()), HYPIXEL_POLARBLUNK);
    assert_eq!(
        core.handle(profiles, now),
        [known(
            request_post(
                "PolarBlunk",
                &["🔗 Linked to <@9>.", NOT_BANNED, "📈 SkyBlock level 539."],
                "",
                true
            ),
            POLARBLUNK
        )]
    );
}

#[test]
fn a_level_that_cannot_be_found_says_why_on_the_card() {
    let (mut core, now) = connected_core();
    core.handle(line(REQUEST), now);
    let unknown = Event::Fetched(Fetched {
        fetch: Fetch::Uuid("steve".into()),
        result: Err("timed out".into()),
    });
    assert_eq!(
        core.handle(unknown, now),
        [request_post(
            "Steve",
            &[
                NOT_LINKED,
                NOT_BANNED,
                "📈 Hybridge could not check the SkyBlock level. The Mojang API is not available. Try again later."
            ],
            "",
            true
        )]
    );
}

fn posted(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(line(REQUEST), now);
    core.handle(
        Event::JoinRequestPosted {
            player: "Steve".into(),
            message: Some(CARD),
        },
        now,
    )
}

const CARD: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(70).unwrap(),
};

fn ended(header: &str, color: u32) -> Action {
    Action::EditMessage {
        message: CARD,
        card: Card {
            color,
            head_uuid: Some(STEVE.into()),
            sections: vec![header.into(), format!("{NOT_LINKED}\n{NOT_BANNED}")],
            buttons: vec![],
            ..request_card("Steve", &[], "", false)
        },
        enabled: false,
    }
}

fn edits(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::EditMessage { .. }))
        .collect()
}

#[test]
fn the_card_says_that_the_player_joined_and_loses_its_button() {
    let (mut core, now) = connected_core_with(without_key());
    assert_eq!(posted(&mut core, now), []);
    assert_eq!(
        edits(core.handle(line(JOINED), now)),
        [ended(
            "## ✅ Join request\n**Steve** joined the guild.",
            GREEN
        )]
    );
    assert_eq!(
        edits(core.handle(Event::Tick, now + Duration::from_secs(300))),
        [],
        "a card that says joined does not expire"
    );
}

#[test]
fn the_card_says_that_the_request_expired_after_five_minutes() {
    let (mut core, now) = connected_core_with(without_key());
    posted(&mut core, now);
    assert_eq!(
        edits(core.handle(Event::Tick, now + Duration::from_secs(299))),
        []
    );
    let later = now + Duration::from_secs(300);
    assert_eq!(
        edits(core.handle(Event::Tick, later)),
        [ended(
            "## ⌛ Join request\nThe request from **Steve** expired.",
            RED
        )]
    );
    assert_eq!(edits(core.handle(line(JOINED), later)), []);
}

#[test]
fn a_player_who_joins_before_discord_names_the_card_still_gets_it_changed() {
    let (mut core, now) = connected_core_with(without_key());
    core.handle(line(REQUEST), now);
    core.handle(line(JOINED), now);
    assert_eq!(
        core.handle(
            Event::JoinRequestPosted {
                player: "Steve".into(),
                message: Some(CARD),
            },
            now
        ),
        [ended(
            "## ✅ Join request\n**Steve** joined the guild.",
            GREEN
        )]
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
                response: Response::Deferred { ephemeral: true },
            },
            Action::SendInGame("g accept Steve".into()),
        ]
    );
    assert_eq!(
        core.handle(line(JOINED), now),
        [
            result("b1", "Accept", JOINED, GREEN),
            audit("Accept", "/accept Steve", JOINED, GREEN),
            Action::Fetch(Fetch::Uuid("steve".into())),
            steve_joined(),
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
    let reply = "KRISTIAAAAAAAAAN has no request to join the guild.";
    assert_eq!(
        core.handle(line("Already in a guild!"), now),
        [
            result("t1", "Accept", reply, RED),
            audit("Accept", "/accept KRISTIAAAAAAAAAN", reply, RED),
        ]
    );
}

#[test]
fn a_card_that_discord_refused_is_not_changed_later() {
    let (mut core, now) = connected_core_with(without_key());
    core.handle(line(REQUEST), now);
    let refused = Event::JoinRequestPosted {
        player: "Steve".into(),
        message: None,
    };
    assert_eq!(core.handle(refused, now), []);
    assert_eq!(edits(core.handle(line(JOINED), now)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + Duration::from_secs(300))),
        []
    );
}

#[test]
fn a_card_that_ended_before_discord_refused_it_has_nothing_to_change() {
    let (mut core, now) = connected_core_with(without_key());
    core.handle(line(REQUEST), now);
    core.handle(line(JOINED), now);
    let refused = Event::JoinRequestPosted {
        player: "Steve".into(),
        message: None,
    };
    assert_eq!(core.handle(refused, now), []);
}
