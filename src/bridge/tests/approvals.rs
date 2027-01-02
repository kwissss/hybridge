use super::member_card_buttons::{card_line, officer_presses, steve_picked};
use super::moderation::{OFFICER, officer_slash, press, said};
use super::panel::{member_press, panel_of, panel_press, text};
use super::*;

const DEMOTED: &str = "[VIP] Steve was demoted from Officer to Member";

const DENIED: &str = "### Your request in Quiet Harbor Lanterns was denied\n<@9> denied `/demote Steve`, so it didn't run.";

const REQUESTED: &str = "-# Requested <t:1700000002:f>";

pub(super) const SECOND_OFFICER: u64 = 9;

pub(super) fn with_approval() -> Settings {
    settings()
        .with_kick_approval(true)
        .with_ban_approval(true)
        .with_demote_approval(true)
}

pub(super) fn press_by(button: &str, user: u64, role: u64, token: &str) -> Event {
    Event::Press(Press {
        user: NonZeroU64::new(user).unwrap(),
        name: "Bob".into(),
        roles: vec![NonZeroU64::new(role).unwrap()],
        ..control_press(
            Interaction {
                id: NonZeroU64::new(700).unwrap(),
                token: token.into(),
            },
            button,
        )
    })
}

pub(super) fn pressed(token: &str, response: Response) -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(700).unwrap(),
            token: token.into(),
        },
        response,
    }
}

// The request of an officer's action on Steve, as it is 2 seconds after the wall start.
pub(super) fn waits(id: u64, heading: &str, facts: &str) -> Action {
    let button = |verb: &str, label, kind| Button {
        id: format!("{verb}:{id}"),
        label,
        kind,
        emoji: None,
        disabled: false,
    };
    let text = format!(
        "### {heading}\n{facts}Another officer has to approve this.\n-# Requested by <@7> · Expires <t:1700086402:R>"
    );
    let card = Card {
        buttons: vec![
            button("approve", "Approve", ButtonKind::Green),
            button("deny", "Deny", ButtonKind::Red),
        ],
        ..untitled(&text, YELLOW)
    };
    let channel = OFFICER_CHANNEL;
    known(untagged_post(Post::Card { channel, card }), STEVE)
}

pub(super) const REQUEST: MessageRef = MessageRef {
    channel: OFFICER_CHANNEL,
    message: NonZeroU64::new(4000).unwrap(),
};

// The edit of the request on Steve, whose message has the name from `posted_request`. Only an
// end turns the buttons off.
pub(super) fn request_edit(text: &str, color: u32, ended: bool) -> Action {
    let edit = Action::EditMessage {
        message: REQUEST,
        card: untitled(text, color),
        enabled: !ended,
        pings: Vec::new(),
    };
    known(edit, STEVE)
}

pub(super) fn posted_request(core: &mut Core, asked: &[Action], now: Instant) {
    core.handle(posted(asked, Some(REQUEST)), now);
}

fn no_requests() -> Action {
    Action::Save(Part::PendingApprovals(vec![]))
}

// The answer to a press that the card, and no message of its own, answers.
pub(super) fn taken(token: &str) -> Action {
    pressed(token, Response::Unchanged)
}

// The private answer to a press that the bridge refuses.
fn refused_press(token: &str, text: &str) -> Action {
    pressed(token, Response::PrivateCard(refused_card(text)))
}

pub(super) fn told_to_wait() -> Action {
    Action::Respond {
        interaction: Interaction {
            id: NonZeroU64::new(600).unwrap(),
            token: "t1".into(),
        },
        response: Response::PrivateCard(said(
            "⏳\u{2002}Another officer must approve this. The request is in <#43>.",
            YELLOW,
        )),
    }
}

// The audit entry of an action on Steve that a second officer approved.
pub(super) fn approved_kick(reason: &str, at: u64) -> Action {
    let facts = [
        ("Player", "Steve"),
        ("By", "<@7>"),
        ("Approved by", "<@9>"),
        ("Reason", reason),
    ];
    log_entry("👢", "Member kicked", RED, Some(STEVE), &facts, at)
}

#[test]
fn an_officers_demote_waits_for_a_second_officer_who_approves_it() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    posted_request(&mut core, &asked, now);
    assert_eq!(
        untagged(asked),
        [told_to_wait(), waits(600, "Demote Steve?", "")]
    );
    let now = guild_info_sent(&mut core, now);
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            taken("b9"),
            request_edit(
                "### Demoting Steve\n-# Requested by <@7> · Approved by <@9> <t:1700000004:R>",
                YELLOW,
                false
            ),
            no_requests(),
            Action::SendInGame(format!("g demote {STEVE}")),
        ]
    );
    let facts = [
        ("Player", "Steve"),
        ("Before", "Officer"),
        ("After", "Member"),
        ("By", "<@7>"),
        ("Approved by", "<@9>"),
    ];
    assert_eq!(
        without_last_seen(core.handle(line(DEMOTED), now))[..2],
        [
            request_edit(
                "### Hybridge demoted [VIP] Steve\n-# Requested by <@7> · Approved by <@9> <t:1700000004:R>",
                RED,
                true
            ),
            log_entry("📈", "Member demoted", RED, Some(STEVE), &facts, 4),
        ]
    );
}

#[test]
fn the_officer_who_asked_cannot_answer_their_own_request() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let own = "Another officer or an admin must answer your request.";
    for button in ["approve:600", "deny:600"] {
        assert_eq!(
            core.handle(press_by(button, OFFICER.get(), OFFICER_ROLE, "b1"), now),
            [refused_press("b1", own)]
        );
    }
    // A member without a staff role sees the officer channel only by mistake.
    assert_eq!(
        core.handle(press_by("approve:600", SECOND_OFFICER, 99, "b2"), now),
        [refused_press(
            "b2",
            "Only officers and admins can answer this request."
        )]
    );
    // An admin may answer it.
    let later = guild_info_sent(&mut core, now);
    assert_eq!(
        sends(core.handle(
            press_by("approve:600", SECOND_OFFICER, ADMIN_ROLE, "b3"),
            later
        )),
        [Action::SendInGame(format!("g demote {STEVE}"))]
    );
}

// The officer hears it before the bridge knows the server.
pub(super) fn told(sections: &[&str]) -> Action {
    Action::DirectMessage {
        member: OFFICER,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(RED),
            head: None,
            waits: None,
            sections: sections.iter().map(|text| text.to_string()).collect(),
            buttons: Vec::new(),
        },
    }
}

#[test]
fn an_approval_without_a_connection_keeps_the_request_open() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let offline = refused_card("The bridge is not connected to Hypixel.");
    for token in ["b1", "b2"] {
        let press = press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, token);
        assert_eq!(
            core.handle(press, now),
            [pressed(token, Response::PrivateCard(offline.clone()))]
        );
    }
}

#[test]
fn an_officer_whose_roles_cannot_use_the_command_cannot_answer_its_request() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    core.permissions
        .change(NonZeroU64::new(OFFICER_ROLE).unwrap(), |row| {
            row.turned_off.push("demote".into());
        });
    for button in ["approve:600", "deny:600"] {
        assert_eq!(
            core.handle(press_by(button, SECOND_OFFICER, OFFICER_ROLE, "b1"), now),
            [refused_press(
                "b1",
                "Your roles can't use `/demote`, so another officer or an admin must answer this request."
            )]
        );
    }
    let later = guild_info_sent(&mut core, now);
    assert_eq!(
        sends(core.handle(
            press_by("approve:600", SECOND_OFFICER, ADMIN_ROLE, "b2"),
            later
        )),
        [Action::SendInGame(format!("g demote {STEVE}"))]
    );
}

#[test]
fn a_denied_request_tells_the_officer_who_asked() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    posted_request(&mut core, &asked, now);
    assert_eq!(
        core.handle(
            press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            taken("b9"),
            request_edit(
                "### The demotion of Steve was denied\n-# Requested by <@7> · Denied by <@9> <t:1700000002:R>",
                RED,
                true
            ),
            log_entry(
                "❌",
                "Request denied",
                RED,
                Some(STEVE),
                &[
                    ("Command", "/demote Steve"),
                    ("By", "<@7>"),
                    ("Denied by", "<@9>")
                ],
                2
            ),
            told(&[DENIED, REQUESTED]),
            no_requests(),
        ]
    );
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b8"),
            now
        ),
        [refused_press("b8", "This request already ended.")]
    );
}

#[test]
fn a_request_ends_unanswered_after_24_hours() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let asked = core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    posted_request(&mut core, &asked, now);
    sends_over_time(&mut core, Vec::new(), now);
    member_list_came(&mut core, now + Duration::from_secs(86_340));
    assert_eq!(
        without_saves(core.handle(Event::Tick, now + Duration::from_secs(86_399))),
        []
    );
    let end = now + Duration::from_secs(86_400);
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            end
        ),
        [
            refused_press("b9", "This request already ended."),
            request_edit(
                "### The request to demote Steve expired\n-# Requested by <@7> · Expired <t:1700086402:R>",
                YELLOW,
                true
            ),
            log_entry(
                "⌨️",
                "Request expired",
                YELLOW,
                Some(STEVE),
                &[
                    ("Command", "/demote Steve"),
                    ("By", "<@7>"),
                    ("Reason", "Nobody approved it within 24 hours")
                ],
                86_402
            ),
            told(&[
                "### Your request in Quiet Harbor Lanterns expired\nNobody approved `/demote Steve` within 24 hours, so it didn't run.",
                REQUESTED,
            ]),
            no_requests(),
        ]
    );
    assert_eq!(core.handle(Event::Tick, end), []);
}

#[test]
fn admins_skip_the_approval() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let mut command = officer_slash("demote", &["Steve"], "t1");
    if let Event::SlashCommand(slash) = &mut command {
        slash.roles = vec![NonZeroU64::new(ADMIN_ROLE).unwrap()];
    }
    let later = guild_info_sent(&mut core, now);
    assert_eq!(
        sends(core.handle(command, later)),
        [Action::SendInGame(format!("g demote {STEVE}"))]
    );
}

pub(super) fn name_check(check: u64, id: u64, token: &str, value: &str) -> Event {
    Event::Press(Press {
        kind: PressKind::Form,
        values: vec![value.into()],
        user: OFFICER,
        roles: vec![NonZeroU64::new(OFFICER_ROLE).unwrap()],
        ..control_press(
            Interaction {
                id: NonZeroU64::new(id).unwrap(),
                token: token.into(),
            },
            format!("check:{check}"),
        )
    })
}

pub(super) fn kick_with_name_check(
    core: &mut Core,
    player: &str,
    id: u64,
    now: Instant,
) -> Vec<Action> {
    let mut command = officer_slash("kick", &[player, "spam"], "t1");
    if let Event::SlashCommand(slash) = &mut command {
        slash.interaction.id = NonZeroU64::new(id).unwrap();
    }
    core.handle(command, now);
    core.handle(press(&format!("confirm:{id}"), "b1"), now);
    core.handle(name_check(id, id + 200, "m1", player), now)
}

#[test]
fn admins_turn_approval_on_for_each_action_on_the_limits_page() {
    let (mut core, now) = ready_core_with(ranked_kept());
    read_ranks(&mut core, now);
    let opened = core.handle(
        member_press("open:limits", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let shown = text(panel_of(&opened));
    assert!(shown.contains("### Approval requests"), "{shown}");
    let actions = core.handle(panel_press("toggle:approval.kick", &[], "b1"), now);
    assert_eq!(
        super::setting_entries::audits(&actions),
        ["Approval of kicks · Staff › Limits\n**Before** · off\n**After** · on"]
    );
    let submitted = kick_with_name_check(&mut core, "Steve", 600, now);
    assert_eq!(
        untagged(submitted)[1],
        waits(800, "Kick Steve from the guild?", "**Reason** · spam\n")
    );
}

#[test]
fn a_demote_from_the_member_card_waits_for_approval_too() {
    let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
    let later = steve_picked(&mut core, now);
    let pressed = untagged(officer_presses(&mut core, "demote", later));
    assert_eq!(
        card_line(super::panel::panel_of(&pressed)),
        "⏳\u{2002}Another officer must approve this. The request is in <#43>."
    );
    let [
        _,
        Action::Post {
            post: Post::Card { channel, card },
            ..
        },
    ] = pressed.as_slice()
    else {
        panic!("{pressed:?}");
    };
    assert_eq!(*channel, OFFICER_CHANNEL);
    assert_eq!(card.buttons[0].id, "approve:901");
}

pub(super) fn steve_an_officer(core: &mut Core, now: Instant) {
    core.handle(slash("list", 9, "t0"), now);
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        members_page::listed("[VIP] Steve ●  ", &[true]),
        line(""),
        line("                             -- Member --"),
    ]);
    members_page::feed(core, list, now);
}

// Steve is an Officer, so /setrank Steve Member demotes him, while a rank above his promotes.
#[test]
fn a_setrank_to_a_lower_rank_waits_for_approval_like_a_demote() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    steve_an_officer(&mut core, now);
    assert_eq!(
        untagged(core.handle(officer_slash("setrank", &["Steve", "Member"], "t1"), now)),
        [told_to_wait(), waits(600, "Demote Steve to Member?", "")]
    );
    let later = guild_info_sent(&mut core, now);
    assert_eq!(
        sends(core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            later
        )),
        [Action::SendInGame(format!("g setrank {STEVE} Member"))]
    );

    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    let later = guild_info_sent(&mut core, now);
    assert_eq!(
        sends(core.handle(officer_slash("setrank", &["Steve", "Officer"], "t1"), later)),
        [Action::SendInGame(format!("g setrank {STEVE} Officer"))]
    );
}
