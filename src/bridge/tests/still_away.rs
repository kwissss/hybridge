// The direct message after an inactivity notice ran out, and the form that its button opens.
use super::accounts::{forcelink, unlink_slash};
use super::head_emojis::{head, listed};
use super::inactivity::{confirmed, member_slash};
use super::notice_dms::{PLACES, core_in, dm, on_server};
use super::player_links::{directory_knows, id, link, press};
use super::*;

const TWO_WEEKS: u64 = 14 * 86_400;
const LINK_FIRST: &str = "Link your Minecraft account first, with /link on Discord.";
const UNREADABLE: &str =
    "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month.";

// Discord keeps the button over a restart, so its ID stays as it is here.
pub(super) fn still_away_button() -> Button {
    Button {
        id: "still-away:open".into(),
        label: "I'm still away",
        kind: ButtonKind::Grey,
        emoji: None,
        disabled: false,
    }
}

fn linked() -> Kept {
    Kept {
        links: vec![link(9, "Steve")],
        player_names: directory_knows(&["Steve", "Alex"]),
        ..Kept::default()
    }
}

fn notice(reason: &str, until: SystemTime) -> InactivityNotice {
    InactivityNotice {
        member: id(9),
        reason: reason.into(),
        until,
    }
}

fn grace(until: SystemTime) -> InactivityGrace {
    InactivityGrace {
        member: id(9),
        until,
    }
}

fn saved(reason: &str, until: u64) -> Action {
    Action::Save(Part::InactivityNotices(vec![notice(reason, wall(until))]))
}

fn in_dm(event: Event, kind: PressKind, values: &[&str]) -> Event {
    let Event::Press(press) = event else {
        unreachable!()
    };
    Event::Press(Press {
        kind,
        server: None,
        values: values.iter().map(|&value| value.into()).collect(),
        ..press
    })
}

fn opens(core: &mut Core, now: Instant) -> Vec<Action> {
    let pressed = press("still-away:open", 9);
    core.handle(in_dm(pressed, PressKind::Control, &[]), now)
}

fn sends(core: &mut Core, length: &str, reason: &str, now: Instant) -> Vec<Action> {
    let sent = press("still-away:set", 9);
    core.handle(in_dm(sent, PressKind::Form, &[length, reason]), now)
}

fn answered(card: Card) -> Action {
    Action::Respond {
        interaction: interaction("b1"),
        response: Response::PrivateCard(card),
    }
}

fn refused(text: &str) -> Action {
    answered(refused_card(text))
}

// When Steve's notice ran out, in a server with an icon.
fn ended(core: &mut Core, now: Instant) -> Card {
    let ended = core.handle(Event::Tick, now + Duration::from_secs(98));
    let sent = ended.into_iter().find_map(|action| match action {
        Action::DirectMessage { member, card } if member == id(9) => Some(card),
        _ => None,
    });
    sent.expect("a direct message")
}

// The message, the answer after the form, and the post in the officer channel.
pub(super) fn samples() -> [Card; 3] {
    let (mut core, now) = ready_core_with(linked());
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    let mut sent = sends(&mut core, "2w", "off to the sea", now);
    let (Some(Action::PostCard { card: post, .. }), Action::Respond { response, .. }) =
        (sent.pop(), sent.remove(0))
    else {
        unreachable!()
    };
    let Response::PrivateCard(set) = response else {
        unreachable!()
    };
    [ended_dm(Some("Moonlit Harbor"), true), set, post]
}

fn ended_dm(guild: Option<&str>, icon: bool) -> Card {
    let kept = Kept {
        inactivity_notices: vec![notice("vacation", wall(100))],
        ..linked()
    };
    let (mut core, now) = core_in(guild, icon, kept);
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    ended(&mut core, now)
}

#[test]
fn the_message_names_the_guild_and_the_linked_account() {
    for (guild, icon, shown) in PLACES {
        let first = format!(
            "### Your inactivity notice in {shown} ended\n\
             If you're still away, press the button to set a new one."
        );
        let head = head(STEVE, 77).replace('\u{2002}', " ");
        let small = format!("-# Linked account · {head}Steve");
        let expected = dm(YELLOW, icon, &[&first, &small], vec![still_away_button()]);
        assert_eq!(ended_dm(guild, icon), expected, "{guild:?} {icon}");
    }
}

#[test]
fn without_a_link_the_message_comes_without_the_small_line() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_notices: vec![notice("vacation", wall(100))],
        ..linked()
    });
    core.handle(on_server(false), now);
    core.handle(unlink_slash(3, "<@9>", &[ADMIN_ROLE]), now);
    let ended_text = "### Your inactivity notice in the guild ended\n\
                      If you're still away, press the button to set a new one.";
    let expected = dm(YELLOW, false, &[ended_text], vec![still_away_button()]);
    assert_eq!(ended(&mut core, now), expected);
}

// No message went out since the start, so the press is one after a restart.
#[test]
fn the_button_opens_a_form_with_the_limits_of_the_command() {
    let (mut core, now) = ready_core_with(linked());
    let field = |label: &str, max_length, required| FormField {
        label: label.into(),
        value: String::new(),
        long: false,
        max_length,
        required,
    };
    let form = Action::PanelRespond {
        interaction: interaction("b1"),
        response: PanelResponse::Form {
            id: "still-away:set".into(),
            title: "Inactivity notice".into(),
            fields: vec![
                field("How long, for example 3 days or 2 weeks", 32, true),
                field("Why you are away", 100, false),
            ],
        },
    };
    assert_eq!(opens(&mut core, now), std::slice::from_ref(&form));
    assert_eq!(opens(&mut core, now), [form]);
}

#[test]
fn the_form_sets_a_notice_and_replaces_one_that_is_there() {
    for kept in [vec![], vec![notice("exams", wall(1000))]] {
        let (mut core, now) = ready_core_with(Kept {
            inactivity_notices: kept,
            ..linked()
        });
        assert_eq!(
            sends(&mut core, " 2 weeks ", "off to\nthe sea", now),
            [
                answered(confirmed(
                    STEVE,
                    &[
                        "✅\u{2002}**Your inactivity notice is set.**\n\
                         It ends on <t:1701209602:f>, <t:1701209602:R>.\n\
                         **Reason** · off to the sea",
                        "-# If you come back earlier, end it with `/back`.",
                    ]
                )),
                saved("off to the sea", 2 + TWO_WEEKS),
                card_to(
                    OFFICER_CHANNEL,
                    sectioned(
                        &[
                            "**Steve** will be inactive until <t:1701209602:f>, <t:1701209602:R>",
                            "**Reason** · off to the sea",
                        ],
                        YELLOW
                    )
                ),
            ]
        );
    }
}

#[test]
fn a_refused_form_can_be_sent_again_at_once_and_a_second_good_one_has_to_wait() {
    let (mut core, now) = ready_core_with(linked());
    let too_long = "The longest inactivity notice is 30d. Pick a shorter one.";
    let long_reason = "a".repeat(101);
    for (length, reason, text) in [
        ("soon", "", UNREADABLE),
        ("31d", "", too_long),
        (
            "2w",
            long_reason.as_str(),
            "The reason is too long. Shorten it to 100 characters or fewer.",
        ),
    ] {
        assert_eq!(sends(&mut core, length, reason, now), [refused(text)]);
    }
    let set = sends(&mut core, "2w", "", now);
    assert!(set.contains(&saved("", 2 + TWO_WEEKS)), "{set:?}");
    let wait = || {
        answered(answer(
            "Inactivity notice",
            "Wait a few seconds before you use /inactivity again.",
            RED,
        ))
    };
    let soon = now + Duration::from_millis(9999);
    assert_eq!(sends(&mut core, "3w", "", soon), [wait()]);
    // A form that has to wait does not end the wait.
    assert_eq!(sends(&mut core, "soon", "", soon), [wait()]);
    assert_eq!(sends(&mut core, "3w", "", soon), [wait()]);
    let later = now + Duration::from_secs(10);
    let set = sends(&mut core, "2w", "", later);
    assert!(set.contains(&saved("", 12 + TWO_WEEKS)), "{set:?}");
}

#[test]
fn the_form_and_the_command_share_their_cooldown() {
    let (mut core, now) = ready_core_with(linked());
    // The command starts its cooldown also when it is refused.
    core.handle(member_slash("inactivity", &["soon", ""]), now);
    let refused = sends(&mut core, "2w", "", now);
    assert!(
        format!("{refused:?}").contains("Wait a few seconds"),
        "{refused:?}"
    );
    let later = now + Duration::from_secs(10);
    sends(&mut core, "2w", "", later);
    let refused = core.handle(member_slash("inactivity", &["2w", ""]), later);
    assert!(
        format!("{refused:?}").contains("Wait a few seconds"),
        "{refused:?}"
    );
}

// The member has the form open while the link changes or goes.
#[test]
fn the_button_and_the_form_act_for_the_link_of_that_moment() {
    let (mut core, now) = ready_core_with(linked());
    opens(&mut core, now);
    core.handle(forcelink(3, &[ADMIN_ROLE], "9", "Alex"), now);
    let set = sends(&mut core, "2w", "", now);
    assert!(
        format!("{set:?}").contains("**Alex** will be inactive"),
        "{set:?}"
    );
    core.handle(unlink_slash(3, "<@9>", &[ADMIN_ROLE]), now);
    assert_eq!(opens(&mut core, now), [refused(LINK_FIRST)]);
    assert_eq!(sends(&mut core, "2w", "", now), [refused(LINK_FIRST)]);
}

#[test]
fn a_notice_from_the_form_ends_the_grace_and_a_refused_form_keeps_it() {
    let (mut core, now) = ready_core_with(Kept {
        inactivity_graces: vec![grace(wall(1000))],
        ..linked()
    });
    let refused = sends(&mut core, "soon", "", now);
    let graces = |action: &Action| matches!(action, Action::Save(Part::InactivityGraces(_)));
    assert!(!refused.iter().any(graces), "{refused:?}");
    let set = sends(&mut core, "2w", "", now);
    let gone = Action::Save(Part::InactivityGraces(vec![]));
    assert!(set.contains(&gone), "{set:?}");
}
