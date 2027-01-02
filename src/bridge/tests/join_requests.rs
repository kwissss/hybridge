use super::expired_requests::{offers_invite, without_button};
use super::moderation::{
    audit, button_interaction, officer_slash, press, refusal_card, result, result_refused,
    slash_interaction,
};
use super::player_links::{MOJANG_POLARBLUNK, directory_knows, link};
use super::request_causes::{logged, named_player};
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
// A profile with no field but its level, and so no skill experience.
pub(super) const NO_STATS: &str = "Catacombs 0 · Slayers 0/0/0/0/0/0";
// Hypixel answers as soon as connected_core is there.
pub(super) const READ: &str = "-# Updated <t:1700000002:R>.";

// Hypixel reads /guild accept as a join request only inside a guild, so an accept waits until
// the member list shows the account in one.
fn in_guild_core() -> (Core, Instant) {
    settled_core()
}

fn accept_button(player: &str) -> Button {
    Button {
        id: format!("join-accept:{player}"),
        label: "Accept",
        danger: false,
        emoji: None,
        disabled: false,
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
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(YELLOW),
        head: None,
        waits: None,
        sections,
        buttons: if accept {
            vec![accept_button(player)]
        } else {
            vec![]
        },
    }
}

pub(super) fn request_post(player: &str, facts: &[&str], note: &str, accept: bool) -> Action {
    untagged_post(Post::Card {
        channel: OFFICER_CHANNEL,
        card: request_card(player, facts, note, accept),
    })
}

// The player directory knows Steve, so his request needs no Mojang.
pub(super) fn without_key() -> (Settings, Kept) {
    (
        settings().with_lookups(false),
        Kept {
            player_names: directory_knows(&["Steve"]),
            ..Kept::default()
        },
    )
}

#[test]
fn a_join_request_goes_to_the_officers_with_an_accept_button() {
    let post = |channel| {
        let post = untagged_post(Post::Card {
            channel,
            card: request_card("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
        });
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
                settings
                    .with_officer_channel(officer_channel)
                    .with_log_channel(log_channel),
                kept,
            )
        });
        assert_eq!(
            without_saves(untagged(core.handle(line(REQUEST), Instant::now()))),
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
            .any(|action| matches!(
                action,
                Action::Post {
                    post: Post::Card { .. },
                    ..
                }
            )),
        "a chat line is no join request"
    );
}

#[test]
fn without_a_key_the_card_has_no_skyblock_level() {
    let (mut core, now) = connected_core_with({
        let (settings, kept) = open_waitlist();
        (
            settings.with_lookups(false),
            Kept {
                waitlist: state(&[9, 8], None),
                ..kept
            },
        )
    });
    let mut actions = core.handle(line(REQUEST), now);
    actions.retain(|action| *action != Action::SendInGame("g info".into()));
    assert_eq!(
        untagged(actions),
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
        [Action::Fetch(Fetch::UuidOfName("polarblunk".into()))]
    );
    assert_eq!(
        without_saves(core.handle(
            fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
            now
        )),
        [
            logged(
                "profiles",
                HypixelKey::Application,
                Cause::JoinRequest(named_player("PolarBlunk"))
            ),
            Action::Fetch(Fetch::Profiles(POLARBLUNK)),
        ]
    );
    let profiles = fetched(Fetch::Profiles(POLARBLUNK), HYPIXEL_POLARBLUNK);
    assert_eq!(
        without_player_history(untagged(core.handle(profiles, now))),
        [known(
            request_post(
                "PolarBlunk",
                &[
                    "🔗 Linked to <@9>.",
                    NOT_BANNED,
                    "📈 SkyBlock level 539.",
                    NO_STATS,
                    READ
                ],
                "",
                true
            ),
            POLARBLUNK
        )]
    );
}

// The request's first lookup names the player, so a newer owner of the name during the level
// lookup changes nothing on the card.
#[test]
fn the_card_names_the_player_whom_the_first_lookup_found() {
    let (mut core, now) = connected_core_with(Kept {
        links: vec![link(9, "PolarBlunk")],
        ..Kept::default()
    });
    core.handle(polarblunk_request(), now);
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), MOJANG_POLARBLUNK),
        now,
    );
    let later = now + Duration::from_secs(1);
    let new_owner = format!(r#"{{"id":"{CARL}","name":"PolarBlunk"}}"#);
    core.handle(
        fetched(Fetch::UuidOfName("polarblunk".into()), &new_owner),
        later,
    );
    let profiles = fetched(Fetch::Profiles(POLARBLUNK), HYPIXEL_POLARBLUNK);
    assert_eq!(
        without_player_history(untagged(core.handle(profiles, later))),
        [known(
            request_post(
                "PolarBlunk",
                &[
                    "🔗 Linked to <@9>.",
                    NOT_BANNED,
                    "📈 SkyBlock level 539.",
                    NO_STATS,
                    "-# Updated <t:1700000003:R>."
                ],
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
        fetch: Fetch::UuidOfName("steve".into()),
        result: Err("timed out".into()),
    });
    assert_eq!(
        untagged(core.handle(unknown, now)),
        [request_post(
            "Steve",
            &[
                NOT_LINKED,
                NOT_BANNED,
                "📈 Couldn't check the SkyBlock level. The Mojang API is not available. Try again later."
            ],
            "",
            true
        )]
    );
}

pub(super) fn request_posted(core: &mut Core, now: Instant) -> Vec<Action> {
    let post = core.handle(line(REQUEST), now);
    core.handle(posted(&post, Some(CARD)), now)
}

pub(super) const CARD: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(70).unwrap(),
};

fn ended(header: &str, color: u32) -> Action {
    Action::EditMessage {
        message: CARD,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(color),
            head: Some(CardHead::Thumbnail(STEVE)),
            waits: None,
            sections: vec![header.into(), format!("{NOT_LINKED}\n{NOT_BANNED}")],
            buttons: vec![],
        },
        enabled: false,
        pings: Vec::new(),
    }
}

pub(super) fn edits(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::EditMessage { .. }))
        .collect()
}

#[test]
fn the_card_says_that_the_player_joined_and_loses_its_button() {
    let (mut core, now) = connected_core_with(without_key());
    assert_eq!(request_posted(&mut core, now), []);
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
    request_posted(&mut core, now);
    assert_eq!(
        edits(core.handle(Event::Tick, now + Duration::from_secs(299))),
        []
    );
    let later = now + Duration::from_secs(300);
    assert_eq!(
        edits(core.handle(Event::Tick, later)),
        [offers_invite(CARD)]
    );
}

#[test]
fn a_player_who_joins_before_discord_names_the_card_still_gets_it_changed() {
    let (mut core, now) = connected_core_with(without_key());
    let post = core.handle(line(REQUEST), now);
    core.handle(line(JOINED), now);
    assert_eq!(
        core.handle(posted(&post, Some(CARD)), now),
        [ended(
            "## ✅ Join request\n**Steve** joined the guild.",
            GREEN
        )]
    );
}

#[test]
fn an_officer_accepts_a_join_request_with_the_button() {
    let (mut core, now) = in_guild_core();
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
        after_the_wait(&mut core, line(JOINED), now),
        [
            result(
                button_interaction("b1"),
                "Hybridge accepted **[VIP] Steve** into the guild.",
                GREEN
            ),
            entry_at(
                "Join request accepted",
                JOINED,
                GREEN,
                None,
                &[("Player", "Steve"), ("By", "<@7>")],
                3
            ),
            Action::Fetch(Fetch::UuidOfName("steve".into())),
            steve_joined(),
        ]
    );
}

#[test]
fn only_officers_can_accept() {
    let (mut core, now) = ready_core();
    let mut attempt = press("join-accept:Steve", "b1");
    if let Event::Press(press) = &mut attempt {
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
                response: Response::PrivateCard(refusal_card(text)),
            },
            audit("Accept", "/accept Steve", text, RED),
        ]
    );
}

#[test]
fn accept_also_works_as_a_slash_command() {
    let (mut core, now) = in_guild_core();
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
    let (mut core, now) = in_guild_core();
    core.handle(officer_slash("accept", &["TIDEWATERRRRRRRR"], "t1"), now);
    // Captured from Hypixel, which reads the command as accepting an invitation.
    let reply = "TIDEWATERRRRRRRR has no request to join the guild.";
    assert_eq!(
        core.handle(line("Already in a guild!"), now),
        [
            result_refused(
                slash_interaction("t1"),
                "**TIDEWATERRRRRRRR** has no request to join the guild."
            ),
            entry_at(
                "Accept",
                reply,
                RED,
                Some(members_page::BRIDGE_ACCOUNT),
                &[("Player", "TIDEWATERRRRRRRR"), ("By", "<@7>")],
                3
            ),
        ]
    );
}

#[test]
fn a_card_that_discord_refused_is_not_changed_later() {
    let (mut core, now) = connected_core_with(without_key());
    let post = core.handle(line(REQUEST), now);
    assert_eq!(core.handle(posted(&post, None), now), []);
    assert_eq!(edits(core.handle(line(JOINED), now)), []);
    assert_eq!(
        edits(core.handle(Event::Tick, now + Duration::from_secs(300))),
        []
    );
}

#[test]
fn a_card_that_ended_before_discord_refused_it_has_nothing_to_change() {
    let (mut core, now) = connected_core_with(without_key());
    let post = core.handle(line(REQUEST), now);
    core.handle(line(JOINED), now);
    assert_eq!(core.handle(posted(&post, None), now), []);
}

#[test]
fn two_requests_from_one_player_keep_their_own_cards() {
    let (mut core, now) = connected_core_with(without_key());
    let first = core.handle(line(REQUEST), now);
    let minute = Duration::from_secs(60);
    let second = core.handle(line(REQUEST), now + minute);
    let second_card = MessageRef {
        channel: OFFICER_CHANNEL,
        message: NonZeroU64::new(71).unwrap(),
    };
    // Discord may name the second card first.
    core.handle(posted(&second, Some(second_card)), now + minute);
    core.handle(posted(&first, Some(CARD)), now + minute);
    assert_eq!(
        edits(core.handle(Event::Tick, now + 5 * minute)),
        [without_button(CARD)],
        "only the newest card offers an invite"
    );
    assert_eq!(
        edits(core.handle(Event::Tick, now + 6 * minute)),
        [offers_invite(second_card)]
    );
}

// The join request comes in one packet with dashed lines, as a query's output does.
#[test]
fn a_join_request_during_a_query_is_still_a_join_request() {
    let (mut core, now) = ready_core();
    let alone = core.handle(line(REQUEST), now);
    let (mut core, now) = ready_core();
    let asked = core.handle(slash("guildinfo", 7, "t1"), now);
    assert!(asked.contains(&Action::SendInGame("g info".into())));
    assert_eq!(core.handle(line(REQUEST), now), alone);
}
