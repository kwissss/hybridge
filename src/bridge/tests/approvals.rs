use super::head_emojis::{head, listed};
use super::member_card_buttons::{card_line, officer_presses, steve_picked};
use super::moderation::{OFFICER, button_interaction, officer_slash, press, said};
use super::panel::{member_press, panel_of, panel_press, text};
use super::*;

const DEMOTED: &str = "[VIP] Steve was demoted from Officer to Member";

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

pub(super) fn waits(id: u64, title: &str, command: &str) -> Action {
    untagged_post(Post::Card {
        channel: OFFICER_CHANNEL,
        card: Card {
            buttons: vec![
                Button {
                    id: format!("approve:{id}"),
                    label: "Approve",
                    danger: true,
                    emoji: None,
                    disabled: false,
                },
                Button {
                    id: format!("deny:{id}"),
                    label: "Deny",
                    danger: false,
                    emoji: None,
                    disabled: false,
                },
            ],
            ..answer(
                title,
                &format!(
                    "<@7> asks for {command}. Another officer can approve it until <t:1700086402:f>."
                ),
                YELLOW,
            )
        },
    })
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
    assert_eq!(
        untagged(core.handle(officer_slash("demote", &["Steve"], "t1"), now)),
        [told_to_wait(), waits(600, "Demote", "/demote Steve")]
    );
    let now = guild_info_sent(&mut core, now);
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer(
                    "Demote",
                    "<@9> approved it. Running /demote Steve…",
                    YELLOW
                ))
            ),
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
            Action::EditResponse {
                interaction: button_interaction("b9"),
                card: said(
                    "Hybridge demoted **[VIP] Steve** from Officer to Member.",
                    RED
                )
            },
            log_entry("📈", "Member demoted", RED, Some(STEVE), &facts, 4),
        ]
    );
}

#[test]
fn the_officer_who_asked_cannot_answer_their_own_request() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let own = || {
        Response::PrivateCard(answer(
            "Approval",
            "Another officer or an admin must answer your request.",
            RED,
        ))
    };
    for button in ["approve:600", "deny:600"] {
        assert_eq!(
            core.handle(press_by(button, OFFICER.get(), OFFICER_ROLE, "b1"), now),
            [pressed("b1", own())]
        );
    }
    // A member without a staff role sees the officer channel only by mistake.
    assert_eq!(
        core.handle(press_by("approve:600", SECOND_OFFICER, 99, "b2"), now),
        [pressed(
            "b2",
            Response::PrivateCard(answer(
                "Approval",
                "Only officers and admins can answer this request.",
                RED
            ))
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

pub(super) fn told(text: &str) -> Action {
    Action::DirectMessage {
        member: OFFICER,
        card: Card {
            footnote: None,
            spaced: false,
            undivided_buttons: false,
            color: Some(RED),
            head: None,
            waits: None,
            sections: vec![text.into()],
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
            [pressed(
                "b1",
                Response::PrivateCard(answer(
                    "Approval",
                    "Your roles can't use /demote, so another officer or an admin must answer this request.",
                    RED
                ))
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
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    assert_eq!(
        core.handle(
            press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
            now
        ),
        [
            pressed(
                "b9",
                Response::UpdateCard(answer("Demote", "<@9> denied /demote Steve.", RED))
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
            told("<@9> denied your request for /demote Steve."),
        ]
    );
    assert_eq!(
        core.handle(
            press_by("approve:600", SECOND_OFFICER, OFFICER_ROLE, "b8"),
            now
        ),
        [pressed(
            "b8",
            Response::UpdateCard(answer("Approval", "This request ended.", RED))
        )]
    );
}

#[test]
fn the_denial_dm_shows_the_head_of_a_player_whom_the_directory_knew() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    core.handle(listed(&[(STEVE.as_str(), 77)]), now);
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
    let denied = core.handle(
        press_by("deny:600", SECOND_OFFICER, OFFICER_ROLE, "b9"),
        now,
    );
    assert_eq!(
        denied.last(),
        Some(&told(&format!(
            "{}<@9> denied your request for /demote Steve.",
            head(STEVE, 77)
        )))
    );
}

#[test]
fn a_request_ends_unanswered_after_24_hours() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
    read_ranks(&mut core, now);
    core.handle(officer_slash("demote", &["Steve"], "t1"), now);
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
            pressed(
                "b9",
                Response::UpdateCard(answer("Approval", "This request ended.", RED))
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
            told("Nobody approved your request for /demote Steve within 24 hours."),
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
        ["Approval of kicks · Staff › Limits\n**Before:** off\n**After:** on"]
    );
    let submitted = kick_with_name_check(&mut core, "Steve", 600, now);
    assert_eq!(
        untagged(submitted)[1],
        waits(800, "Kick", "/kick Steve spam")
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

// Steve is an Officer, so /setrank Steve Member demotes him, while a rank above his promotes.
#[test]
fn a_setrank_to_a_lower_rank_waits_for_approval_like_a_demote() {
    let (mut core, now) = ready_core_with((with_approval(), ranked_kept()));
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
    members_page::feed(&mut core, list, now);
    assert_eq!(
        untagged(core.handle(officer_slash("setrank", &["Steve", "Member"], "t1"), now)),
        [
            told_to_wait(),
            waits(600, "Set Rank", "/setrank Steve Member")
        ]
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
