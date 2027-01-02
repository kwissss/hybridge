use super::bans::ban;
use super::coleweight::{GOOD, at_place, coleweight, coleweight_on};
use super::coleweight_joins::{linked_steve, seconds};
use super::escaped_officer_names::admin_slash;
use super::expired_requests::EXPIRY;
use super::join_requests::{
    CARD, JOINED, NOT_LINKED, REQUEST, edits, request_posted, skycrypt, without_key,
};
use super::lookups::profiles;
use super::moderation::{button_interaction, officer_slash, press};
use super::unnamed_request_cards::{mojang, unnamed_card};
use super::*;

const DENIED_BY: &str = "-# Denied by <@7> <t:1700000003:R>";

pub(super) fn on_card(control: &str, message: MessageRef, token: &str) -> Event {
    let mut pressed = press(control, token);
    if let Event::Press(press) = &mut pressed {
        press.message = Some(message);
    }
    pressed
}

pub(super) fn deny(message: MessageRef) -> Event {
    on_card("join-deny:Steve", message, "b1")
}

pub(super) fn unchanged(token: &str) -> Action {
    Action::Respond {
        interaction: button_interaction(token),
        response: Response::Unchanged,
    }
}

pub(super) fn edited(actions: &[Action]) -> Vec<&Action> {
    (actions.iter())
        .filter(|action| matches!(action, Action::EditMessage { .. }))
        .collect()
}

// With the lines under the heading.
pub(super) fn denied_card(lines: &[&str]) -> Card {
    Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(RED),
        head: Some(CardHead::Thumbnail(STEVE)),
        waits: None,
        sections: vec![format!(
            "### [VIP] Steve's request was denied\n{}",
            lines.join("\n")
        )],
        buttons: vec![skycrypt("Steve")],
    }
}

fn shows(message: MessageRef, card: Card) -> Action {
    Action::EditMessage {
        message,
        card,
        enabled: true,
        pings: Vec::new(),
    }
}

fn denied_entry(player: Option<PlayerUuid>) -> Action {
    let facts = [("Player", "Steve"), ("By", "<@7>")];
    entry_at("Join request denied", "", RED, player, &facts, 3)
}

fn joined_card() -> Card {
    Card {
        color: Some(GREEN),
        sections: vec![format!("### [VIP] Steve joined the guild\n{NOT_LINKED}")],
        ..denied_card(&[])
    }
}

// Steve's card is open, and the bridge account is in its guild.
fn open_card() -> (Core, Instant) {
    let (mut core, now) = settled_core_with(without_key());
    request_posted(&mut core, now);
    (core, now)
}

fn denied() -> (Core, Instant) {
    let (mut core, now) = open_card();
    core.handle(deny(CARD), now);
    (core, now)
}

fn nothing_to_the_game(core: &mut Core, actions: Vec<Action>, now: Instant) {
    assert_eq!(sends_over_time(core, actions, now), []);
}

#[test]
fn an_officer_denies_a_request_in_the_bridge_only() {
    let (mut core, now) = open_card();
    let actions = core.handle(deny(CARD), now);
    assert_eq!(
        actions,
        [
            unchanged("b1"),
            shows(CARD, denied_card(&[DENIED_BY])),
            denied_entry(Some(STEVE)),
        ]
    );
    nothing_to_the_game(&mut core, actions, now);
}

#[test]
fn a_member_without_the_right_cannot_deny() {
    let (mut core, now) = open_card();
    let mut attempt = deny(CARD);
    if let Event::Press(press) = &mut attempt {
        press.roles.clear();
    }
    let text = "Only officers can deny join requests.";
    let facts = [
        ("By", "<@7>"),
        ("Command", "Pressed Deny on Steve's request"),
    ];
    let actions = core.handle(attempt, now);
    assert_eq!(
        actions,
        [
            Action::Respond {
                interaction: button_interaction("b1"),
                response: Response::PrivateCard(answer("Deny", text, RED)),
            },
            entry_at("Deny", text, RED, None, &facts, 3),
        ]
    );
    nothing_to_the_game(&mut core, actions, now);
}

// A command permission gives the right, as it does for /accept.
#[test]
fn a_role_that_may_accept_may_also_deny() {
    const ACCEPTS: NonZeroU64 = NonZeroU64::new(77).unwrap();
    let (settings, kept) = without_key();
    let kept = Kept {
        role_permissions: vec![RolePermissions {
            role: ACCEPTS,
            commands: vec!["accept".into()],
            turned_off: Vec::new(),
            rank_ceiling: None,
        }],
        ..kept
    };
    let (mut core, now) = settled_core_with((settings, kept));
    request_posted(&mut core, now);
    let mut pressed = deny(CARD);
    if let Event::Press(press) = &mut pressed {
        press.roles = vec![ACCEPTS];
    }
    assert_eq!(
        edits(core.handle(pressed, now)),
        [shows(CARD, denied_card(&[DENIED_BY]))]
    );
}

#[test]
fn the_request_of_a_banned_player_can_be_denied() {
    let (settings, kept) = without_key();
    let bans = vec![ban("griefing", None)];
    let (mut core, now) = settled_core_with((settings, Kept { bans, ..kept }));
    request_posted(&mut core, now);
    let actions = core.handle(deny(CARD), now);
    assert_eq!(
        edited(&actions),
        [&shows(
            CARD,
            denied_card(&["🚫 **Banned** · griefing", DENIED_BY])
        )]
    );
    nothing_to_the_game(&mut core, actions, now);
}

#[test]
fn a_request_can_be_denied_while_the_bridge_is_not_connected_to_hypixel() {
    let (mut core, now) = open_card();
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let actions = core.handle(deny(CARD), now);
    assert_eq!(edited(&actions), [&shows(CARD, denied_card(&[DENIED_BY]))]);
    assert!(actions.contains(&denied_entry(Some(STEVE))), "{actions:?}");
    assert_eq!(sends(actions), []);
}

#[test]
fn a_card_that_discord_names_after_the_denial_goes_out_as_denied() {
    for (label, named_after) in [
        ("within the 5 minutes", seconds(1)),
        ("after them", EXPIRY + seconds(1)),
    ] {
        let (mut core, now) = settled_core_with(without_key());
        let post = core.handle(line(REQUEST), now);
        let actions = core.handle(deny(CARD), now);
        assert_eq!(
            actions,
            [unchanged("b1"), denied_entry(Some(STEVE))],
            "{label}"
        );
        nothing_to_the_game(&mut core, actions, now);
        let named = now + named_after;
        assert_eq!(edits(core.handle(Event::Tick, named)), [], "{label}");
        let shown = core.handle(posted(&post, Some(CARD)), named);
        let [Action::EditMessage { message, card, .. }] = shown.as_slice() else {
            panic!("{label}: {shown:?}");
        };
        assert_eq!(
            (*message, card),
            (CARD, &denied_card(&[DENIED_BY])),
            "{label}"
        );
    }
}

#[test]
fn slash_accept_still_lets_a_denied_player_in_and_the_join_ends_the_card() {
    let (mut core, now) = denied();
    let accepted = core.handle(officer_slash("accept", &["Steve"], "t1"), now);
    assert!(accepted.contains(&Action::SendInGame(format!("g accept {STEVE}"))));
    assert_eq!(
        edits(core.handle(line(JOINED), now)),
        [Action::EditMessage {
            message: CARD,
            card: joined_card(),
            enabled: false,
            pings: Vec::new(),
        }]
    );
}

// An officer pressed Accept right before another one pressed Deny.
#[test]
fn an_accept_on_its_way_at_the_denial_ends_the_card_as_joined() {
    let (mut core, now) = open_card();
    core.handle(on_card("join-accept:Steve", CARD, "b2"), now);
    assert_eq!(
        edits(core.handle(deny(CARD), now)),
        [shows(CARD, denied_card(&[DENIED_BY]))]
    );
    let joined = edits(core.handle(line(JOINED), now));
    assert!(
        matches!(&joined[..], [Action::EditMessage { card, .. }] if *card == joined_card()),
        "{joined:?}"
    );
}

#[test]
fn a_ban_shows_on_a_denied_card_that_stays_denied() {
    let (mut core, now) = denied();
    let ban = admin_slash("ban", &["Steve", "griefing"], "t2");
    assert_eq!(
        edits(core.handle(ban, now)),
        [shows(
            CARD,
            denied_card(&["🚫 **Banned** · griefing", DENIED_BY])
        )]
    );
}

#[test]
fn a_late_level_and_a_late_coleweight_reach_a_denied_card() {
    let (mut core, now) = settled_core_with(linked_steve(coleweight_on()));
    core.handle(line(REQUEST), now);
    let post = core.handle(Event::Tick, now + seconds(3));
    core.handle(posted(&post, Some(CARD)), now + seconds(3));
    let denied_by = "-# Denied by <@7> <t:1700000007:R>";
    let level = "**SkyBlock level** · 200";
    let coleweight_line = "**Coleweight** · 727.59 (#17,745)";
    let answer = fetched(profiles(STEVE), &auto_ranks::profile(STEVE, 20_000));
    for (event, lines) in [
        (deny(CARD), vec![denied_by]),
        (answer, vec![level, denied_by]),
        (
            fetched(coleweight(STEVE), GOOD),
            vec![level, coleweight_line, denied_by],
        ),
    ] {
        assert_eq!(
            edits(core.handle(event, now + seconds(4))),
            [shows(CARD, denied_card(&lines))]
        );
    }
}

// The requirements are the ones of when the card went out.
#[test]
fn a_late_coleweight_is_compared_with_the_requirement_on_a_denied_card() {
    let settings = coleweight_on()
        .with_lookups(false)
        .with_max_coleweight_place(Some(5_000));
    let (mut core, now) = settled_core_with(linked_steve(settings));
    core.handle(line(REQUEST), now);
    let post = core.handle(Event::Tick, now + seconds(3));
    core.handle(posted(&post, Some(CARD)), now + seconds(3));
    core.handle(deny(CARD), now + seconds(4));
    let place = fetched(coleweight(STEVE), &at_place(6_560));
    assert_eq!(
        edits(core.handle(place, now + seconds(5))),
        [shows(
            CARD,
            denied_card(&[
                "❌ Top 5,000 in Coleweight (is **#6,560**)",
                "-# Denied by <@7> <t:1700000007:R>"
            ])
        )]
    );
}

#[test]
fn the_end_of_the_five_minutes_changes_nothing_on_a_denied_card() {
    let (mut core, now) = denied();
    for later in [EXPIRY, EXPIRY + seconds(24 * 3600)] {
        assert_eq!(edits(core.handle(Event::Tick, now + later)), []);
    }
}

// Mojang was down at the request, and an officer's command names Steve after the denial.
#[test]
fn a_late_name_keeps_a_denied_card_denied_until_its_player_joins() {
    for joins in [false, true] {
        let (mut core, now) = unnamed_card();
        let actions = core.handle(deny(CARD), now);
        let without_head = Card {
            head: None,
            ..denied_card(&[DENIED_BY])
        };
        assert_eq!(
            actions,
            [
                unchanged("b1"),
                shows(CARD, without_head),
                denied_entry(None)
            ]
        );
        let mut named = match joins {
            true => core.handle(line(JOINED), now),
            false => core.handle(officer_slash("unban", &["Steve"], "t1"), now),
        };
        named.extend(core.handle(mojang(200), now));
        let cards: Vec<Card> = (edits(named).into_iter())
            .filter_map(|edit| match edit {
                Action::EditMessage { card, .. } => Some(card),
                _ => None,
            })
            .collect();
        let expected = if joins { vec![joined_card()] } else { vec![] };
        assert_eq!(cards, expected, "joins: {joins}");
    }
}
