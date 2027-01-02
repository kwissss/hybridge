// The direct messages that the bridge sends on its own name the guild, show the server's icon, and
// link back to the server.
use super::approvals::{SECOND_OFFICER, press_by, with_approval};
use super::head_emojis::{head, listed};
use super::link_notice_buttons::{notice_button, press_in_dm};
use super::members_page::{self, feed, list_of};
use super::moderation::{OFFICER, officer_slash, press};
use super::offers::{SERVER_ICON, open_server};
use super::player_links::{directory_knows, link};
use super::*;

const HARBOR: &str = "Moonlit_Harbor";

// Each guild name that Hypixel showed, and whether the server has an icon, with the name in the
// heading of a message.
const PLACES: [(Option<&str>, bool, &str); 4] = [
    (Some("Moonlit Harbor"), true, "Moonlit Harbor"),
    (Some(HARBOR), true, "Moonlit\\_Harbor"),
    (Some("Moonlit Harbor"), false, "Moonlit Harbor"),
    (None, true, "the guild"),
];

pub(super) fn dm(color: u32, icon: bool, sections: &[&str], mut buttons: Vec<Button>) -> Card {
    buttons.push(open_server());
    Card {
        footnote: None,
        spaced: false,
        undivided_buttons: false,
        color: Some(color),
        head: icon.then(|| CardHead::Picture(SERVER_ICON.into())),
        waits: None,
        sections: sections.iter().map(|text| text.to_string()).collect(),
        buttons,
    }
}

pub(super) fn on_server(icon: bool) -> Event {
    bot_access(BotAccess {
        icon: icon.then(|| SERVER_ICON.into()),
        ..BotAccess::default()
    })
}

// The member list names the guild, or comes without its name.
fn core_in(guild: Option<&str>, icon: bool, kept: Kept) -> (Core, Instant) {
    let (mut core, now) = ready_core_with((with_approval(), kept));
    core.handle(on_server(icon), now);
    core.handle(slash("list", 7, "t0"), now);
    let mut list = list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        line(""),
        line("                             -- Member --"),
        members_page::listed("[VIP] Steve ●  ", &[true]),
    ]);
    match guild {
        Some(name) => list[1] = line(&format!("Guild Name: {name}")),
        None => drop(list.remove(1)),
    }
    feed(&mut core, list, now);
    (core, now)
}

pub(super) fn dms(actions: &[Action]) -> Vec<&Card> {
    (actions.iter())
        .filter_map(|action| match action {
            Action::DirectMessage { member, card } if *member == OFFICER => Some(card),
            _ => None,
        })
        .collect()
}

// Steve's kick with this reason waits for a second officer.
fn kick_asked(core: &mut Core, reason: &str, now: Instant) -> Vec<Action> {
    core.handle(officer_slash("kick", &["Steve", reason], "t1"), now);
    core.handle(press("confirm:600", "b1"), now);
    core.handle(super::approvals::name_check(600, 800, "m1", "Steve"), now)
}

fn denied(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        press_by("deny:800", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        now,
    )
}

#[test]
fn a_denied_request_names_the_guild_and_the_officer_who_denied_it() {
    for (guild, icon, shown) in PLACES {
        let (mut core, now) = core_in(guild, icon, ranked_kept());
        kick_asked(&mut core, "Spamming", now);
        let heading = format!(
            "### Your request in {shown} was denied\n<@9> denied `/kick Steve Spamming`, so it didn't run."
        );
        assert_eq!(
            dms(&denied(&mut core, now)),
            [&dm(
                RED,
                icon,
                &[&heading, "-# Requested <t:1700000002:f>"],
                vec![]
            )],
            "{guild:?} {icon}"
        );
    }
}

#[test]
fn an_unanswered_request_says_so_after_24_hours() {
    for (guild, icon, shown) in PLACES {
        let (mut core, now) = core_in(guild, icon, ranked_kept());
        kick_asked(&mut core, "Spamming", now);
        let heading = format!(
            "### Your request in {shown} expired\nNobody approved `/kick Steve Spamming` within 24 hours, so it didn't run."
        );
        let end = core.handle(Event::Tick, now + Duration::from_secs(86_400));
        assert_eq!(
            dms(&end),
            [&dm(
                RED,
                icon,
                &[&heading, "-# Requested <t:1700000002:f>"],
                vec![]
            )],
            "{guild:?} {icon}"
        );
    }
}

// Discord shows an escape in code marks as typed.
#[test]
fn a_reason_stays_in_the_code_marks_and_shows_no_escape() {
    let (mut core, now) = core_in(Some(HARBOR), true, ranked_kept());
    kick_asked(&mut core, "see `#rules` and my_note <@9>", now);
    let denied = denied(&mut core, now);
    let shown = &dms(&denied)[0].sections[0];
    assert!(
        shown.ends_with(
            "\n<@9> denied `/kick Steve see '#rules' and my_note <@9>`, so it didn't run."
        ),
        "{shown}"
    );
}

// The start ends a request before Hypixel shows the guild and before Discord sends the icon.
#[test]
fn a_restart_names_the_kept_guild_and_shows_no_time() {
    let kept_guild = KeptGuild {
        name: HARBOR.into(),
        members: vec![(STEVE, None)],
        question: None,
    };
    for (kept_guild, shown) in [(Some(kept_guild), "Moonlit\\_Harbor"), (None, "the guild")] {
        let mut core = core_from((
            with_approval().with_server(Some(SERVER)),
            Kept {
                pending_approvals: vec![PendingApproval {
                    post: MessageRef {
                        channel: OFFICER_CHANNEL,
                        message: NonZeroU64::new(5000).unwrap(),
                    },
                    officer: OFFICER,
                    command: "/kick Steve `bad_word`".into(),
                    player_uuid: Some(STEVE),
                }],
                kept_guild,
                ..Kept::default()
            },
        ));
        let started = core.handle(Event::Tick, Instant::now());
        let text = format!(
            "### Your request in {shown} ended\nThe bridge restarted, so `/kick Steve 'bad_word'` didn't run. If it's still needed, run it again."
        );
        assert_eq!(dms(&started), [&dm(RED, false, &[&text], vec![])]);
    }
}

// The head is on the way in the first case and there in the second one.
#[test]
fn no_message_about_a_request_waits_for_a_head_or_shows_one() {
    for heads in [vec![], vec![(STEVE.as_str(), 77)]] {
        let (mut core, now) = core_in(Some(HARBOR), true, ranked_kept());
        core.handle(listed(&heads), now);
        kick_asked(&mut core, "Spamming", now);
        let denied = denied(&mut core, now);
        let sent = dms(&denied);
        assert_eq!(sent.len(), 1, "{denied:?}");
        assert!(!sent[0].sections.concat().contains(&head(STEVE, 77)));
    }
}

fn linked() -> Kept {
    Kept {
        links: vec![link(9, "_Steve_K_")],
        link_notices: vec![link(9, "_Steve_K_")],
        player_names: directory_knows(&["_Steve_K_"]),
        ..Kept::default()
    }
}

#[test]
fn a_link_notice_names_the_guild_and_the_player() {
    for (guild, icon, shown) in PLACES {
        let (mut core, now) = core_in(guild, icon, linked());
        let spoken = core.handle(discord("Alice", "hi"), now);
        let card = spoken.iter().find_map(|action| match action {
            Action::LinkNotice { card, .. } => Some(card),
            _ => None,
        });
        let text = format!(
            "### You are now linked to \\_Steve\\_K\\_ in {shown}\n\
             Hybridge linked you, because \\_Steve\\_K\\_'s Hypixel profile names your Discord account.\n\
             If this isn't your account, press Unlink."
        );
        let uuid = link(9, "_Steve_K_").uuid;
        let buttons = [
            ("keep", "Keep link", ButtonKind::Green),
            ("unlink", "Unlink", ButtonKind::Red),
        ];
        let buttons = buttons.map(|(action, label, kind)| Button {
            id: format!("link-notice:{action}:9:{uuid}"),
            ..notice_button(action, label, kind)
        });
        assert_eq!(
            card,
            Some(&dm(GREEN, icon, &[&text], buttons.into())),
            "{guild:?} {icon}"
        );
    }
}

#[test]
fn a_press_in_the_dm_keeps_the_picture_and_the_link_button() {
    let kept = || Kept {
        links: vec![link(9, "PolarBlunk")],
        player_names: directory_knows(&["PolarBlunk", "Steve"]),
        ..Kept::default()
    };
    let gone = "**Link**\nYou aren't linked anymore. Run /link to link your account.";
    for (action, unlinked, color, text) in [
        ("keep", false, GREEN, "You kept the link to PolarBlunk."),
        (
            "unlink",
            false,
            RED,
            "PolarBlunk is no longer linked to your Discord account.",
        ),
        ("keep", true, RED, gone),
        ("unlink", true, RED, gone),
    ] {
        for icon in [true, false] {
            let (mut core, now) = core_in(None, icon, kept());
            if unlinked {
                core.handle(slash("unlink", 9, "t1"), now);
            }
            let pressed = press_in_dm(&mut core, action, now);
            let card = Card {
                undivided_buttons: true,
                ..dm(color, icon, &[text], vec![])
            };
            assert_eq!(
                pressed[0],
                Action::Respond {
                    interaction: interaction("b1"),
                    response: Response::UpdateCard(card),
                },
                "{action} {unlinked} {icon}"
            );
            let saves =
                (pressed.iter()).any(|action| *action == Action::Save(Part::Links(Vec::new())));
            assert_eq!(saves, action == "unlink" && !unlinked, "{pressed:?}");
        }
    }
}

// The notice of a link, what Keep link makes of it, and the message about a denied request.
pub(super) fn samples() -> [Card; 3] {
    let (mut core, now) = core_in(Some(HARBOR), true, linked());
    let spoken = core.handle(discord("Alice", "hi"), now);
    let notice = spoken.into_iter().find_map(|action| match action {
        Action::LinkNotice { card, .. } => Some(card),
        _ => None,
    });
    let notice = notice.expect("a link notice");
    let keep = super::player_links::press(&notice.buttons[0].id, 9);
    let Event::Press(keep) = keep else {
        unreachable!()
    };
    let keep = Event::Press(Press {
        server: None,
        ..keep
    });
    let kept = match core.handle(keep, now).remove(0) {
        Action::Respond {
            response: Response::UpdateCard(card),
            ..
        } => card,
        other => panic!("{other:?}"),
    };
    let (mut core, now) = core_in(Some(HARBOR), true, ranked_kept());
    kick_asked(&mut core, "Spamming", now);
    let denied = dms(&denied(&mut core, now))[0].clone();
    [notice, kept, denied]
}
