use super::approvals::{SECOND_OFFICER, press_by};
use super::auto_ranks::profile;
use super::bans::{ban, officer, open_page};
use super::escaped_officer_names::admin_slash;
use super::expired_requests::{EXPIRY, expired_card};
use super::join_requests::{
    CARD, NOT_LINKED, REQUEST, edits, request_card, request_posted, without_key,
};
use super::lookups::profiles;
use super::moderation::officer_slash;
use super::unnamed_request_cards::{mojang, unnamed_card, unnamed_request};
use super::waitlist::open_waitlist;
use super::*;

fn ban_steve(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(admin_slash("ban", &["Steve", "griefing"], "t2"), now)
}

// Auto-accept is off, so the officers get a card, which waits for Steve's SkyBlock level.
#[test]
fn a_card_that_waits_for_the_level_shows_a_ban_from_the_meantime() {
    let card = |banned: bool| {
        let (mut core, now) = settled_core_with(open_waitlist());
        let request = core.handle(line(REQUEST), now);
        assert!(
            request.contains(&Action::Fetch(profiles(STEVE))),
            "control: the card waits"
        );
        if banned {
            ban_steve(&mut core, now);
        }
        let posted = core.handle(fetched(profiles(STEVE), &profile(STEVE, 20_000)), now);
        let text = format!("{posted:?}");
        assert!(text.contains("wants to join the guild"), "control: {text}");
        (
            text.contains("**Banned** · griefing"),
            text.contains("join-accept:Steve"),
        )
    };
    assert_eq!(card(false), (false, true), "control: no ban");
    assert_eq!(card(true), (true, false));
}

#[test]
fn a_posted_card_loses_the_accept_button_at_a_ban() {
    // Control: a ban from before the request leaves the button out.
    let (settings, kept) = without_key();
    let bans = vec![ban("griefing", None)];
    let (mut core, now) = ready_core_with((settings, Kept { bans, ..kept }));
    let before = format!("{:?}", core.handle(line(REQUEST), now));
    assert!(before.contains("**Banned** · griefing") && !before.contains("join-accept:Steve"));

    let (mut core, now) = ready_core_with(without_key());
    request_posted(&mut core, now);
    let edited = edits(ban_steve(&mut core, now));
    let without_accept = |edit: &Action| matches!(edit, Action::EditMessage { message: CARD, card, .. } if card.buttons.iter().all(|button| button.label != "Accept"));
    assert!(
        edited.iter().any(without_accept),
        "the card keeps the button: {edited:?}"
    );
}

// The edit of Steve's open card that shows the ban and has no Accept button.
fn shows_ban() -> Action {
    Action::EditMessage {
        message: CARD,
        card: Card {
            head: Some(CardHead::Thumbnail(STEVE)),
            ..request_card(
                "Steve",
                &["🚫 **Banned** · griefing", NOT_LINKED],
                "",
                false,
            )
        },
        enabled: true,
        pings: Vec::new(),
    }
}

#[test]
fn a_ban_from_each_entry_reaches_the_open_card() {
    let slash = || officer_slash("ban", &["Steve", "griefing"], "t2");
    let approve = press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9");
    let form = officer("bans:save", &["Steve", "griefing", ""], "f1");
    let cases = [
        ("/ban", false, vec![slash()]),
        ("an approved /ban", true, vec![slash(), approve]),
        ("the Bans page", false, vec![form]),
    ];
    for (label, approval, events) in cases {
        let (settings, kept) = without_key();
        // An officer's ban waits for the member list.
        let (mut core, now) = settled_core_with((settings.with_ban_approval(approval), kept));
        request_posted(&mut core, now);
        open_page(&mut core, now);
        let mut answers: Vec<Vec<Action>> = (events.into_iter())
            .map(|event| edits(core.handle(event, now)))
            .collect();
        assert_eq!(answers.pop(), Some(vec![shows_ban()]), "{label}");
        assert!(
            answers.iter().all(Vec::is_empty),
            "{label}: before the approval"
        );
    }
}

#[test]
fn a_ban_before_discord_names_the_message_reaches_the_card() {
    let (mut core, now) = ready_core_with(without_key());
    let post = core.handle(line(REQUEST), now);
    assert_eq!(edits(ban_steve(&mut core, now)), []);
    assert_eq!(core.handle(posted(&post, Some(CARD)), now), [shows_ban()]);
}

// Mojang was down at the request, so the card gets the player's UUID in the answer that runs
// the ban.
#[test]
fn a_ban_that_names_the_player_reaches_their_card() {
    let (mut core, now) = unnamed_card();
    assert_eq!(edits(ban_steve(&mut core, now)), []);
    assert_eq!(edits(core.handle(mojang(200), now)), [shows_ban()]);
}

// The card said that the bans could not be checked.
#[test]
fn a_ban_from_before_the_request_shows_once_the_player_gets_a_name() {
    let bans = vec![ban("griefing", None)];
    let kept = Kept {
        bans,
        ..Kept::default()
    };
    let (mut core, now) = settled_core_with((settings().with_lookups(false), kept));
    unnamed_request(&mut core, CARD, now);
    assert_eq!(edits(ban_steve(&mut core, now)), []);
    assert_eq!(edits(core.handle(mojang(200), now)), [shows_ban()]);
}

#[test]
fn an_unban_changes_no_card() {
    let (mut core, now) = ready_core_with(without_key());
    request_posted(&mut core, now);
    ban_steve(&mut core, now);
    let unban = admin_slash("unban", &["Steve"], "t3");
    assert_eq!(edits(core.handle(unban, now)), []);
    let facts = format!("🚫 **Banned** · griefing\n{NOT_LINKED}");
    assert_eq!(
        edits(core.handle(Event::Tick, now + EXPIRY)),
        [Action::EditMessage {
            message: CARD,
            card: expired_card(&facts, vec![]),
            enabled: false,
            pings: Vec::new(),
        }]
    );
}
