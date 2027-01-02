use super::daily_limits::counted;
use super::moderation::{
    KICKED, OFFICER, audit, deferred_privately, modal_interaction, officer_slash, press, refused,
    result, slash_interaction, submit,
};
use super::other_guild::guild_saved;
use super::panel::{PANEL, member_press, panel_of};
use super::player_links::{MOJANG_STEVE, steve_stored};
use super::*;

pub(super) fn steve() -> Event {
    fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE)
}

pub(super) fn ban(reason: &str, until: Option<SystemTime>) -> Ban {
    Ban {
        uuid: STEVE,
        reason: reason.into(),
        officer: OFFICER,
        at: wall(2),
        until,
        left_to_officer: false,
        accounts: [].into(),
    }
}

fn ban_audit(reason: &str, ends: &str) -> Action {
    let facts = [
        ("Player", "Steve"),
        ("By", "<@7>"),
        ("Reason", reason),
        ("Until", ends),
    ];
    entry("Player banned", "", GREEN, Some(STEVE), &facts)
}

fn confirm_buttons(id: u64) -> Vec<Button> {
    vec![
        Button {
            id: format!("confirm:{id}"),
            label: "Confirm",
            danger: true,
            emoji: None,
            disabled: false,
        },
        Button {
            id: format!("cancel:{id}"),
            label: "Cancel",
            danger: false,
            emoji: None,
            disabled: false,
        },
    ]
}

#[test]
fn a_ban_with_slash_asks_to_kick_with_the_name_check() {
    let ceiling = Kept {
        role_permissions: ranked_kept().role_permissions,
        ..Kept::default()
    };
    let (mut core, now) = ready_core_with(ceiling);
    assert_eq!(
        core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now),
        [
            deferred_privately("t1"),
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
    // Without a member list, Steve may still be in the guild, and his rank is not known. The
    // login's member list is on its way.
    assert_eq!(core.handle(steve(), now), [steve_stored()]);
    assert_eq!(
        members_page::feed(&mut core, steve_a_member(), now),
        [
            Action::Save(Part::LastSeen(RowChanges {
                written: vec![Seen {
                    uuid: STEVE,
                    at: wall(2)
                }],
                removed: Vec::new(),
            })),
            Action::EditResponse {
                interaction: slash_interaction("t1"),
                card: Card {
                    buttons: confirm_buttons(600),
                    ..answer(
                        "Kick",
                        "Banned **Steve**. Reason: griefing\nKick Steve now?",
                        YELLOW
                    )
                }
            },
            Action::Save(Part::Bans(vec![Ban {
                left_to_officer: true,
                ..ban("griefing", None)
            }])),
            ban_audit("griefing", "No end"),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Ban, 2)])),
            guild_saved(&[
                (members_page::BRIDGE_ACCOUNT, Some("Guild Master")),
                (STEVE, Some("Member")),
            ]),
            Action::Save(Part::BeenInGuild(true)),
            Action::SetAccountState(AccountState::Speaking),
            super::own_permissions::read_sent(),
        ]
    );
    let later = guild_info_sent(&mut core, now);
    core.handle(press("confirm:600", "b1"), later);
    assert_eq!(
        core.handle(submit("Steve"), later),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::UpdateCard(answer("Kick", "Kicking **Steve**…", YELLOW)),
            },
            Action::SendInGame(format!("g kick {STEVE} griefing")),
        ]
    );
    assert_eq!(
        core.handle(line(KICKED), later)[0],
        result(modal_interaction(), "Kick", KICKED, GREEN)
    );
}

// Hypixel closes the connection for a line over 255 bytes, and the ban stands already.
#[test]
fn the_kick_after_a_ban_is_cut_to_one_line_when_the_filter_grows_its_reason_during_the_wait() {
    let (mut core, now) = ready_core_with(Kept {
        role_permissions: ranked_kept().role_permissions,
        ..Kept::default()
    });
    let reason = ["x"; 50].join(" ");
    core.handle(officer_slash("ban", &["steve", &reason], "t1"), now);
    core.handle(
        member_press("open:messages", &[], &[ADMIN_ROLE], false, "p1"),
        now,
    );
    core.handle(
        panel::panel_press("text:relay.filtered_words", &["x"], "p2"),
        now,
    );
    core.handle(steve(), now);
    members_page::feed(&mut core, steve_a_member(), now);
    let later = guild_info_sent(&mut core, now);
    core.handle(press("confirm:600", "b1"), later);
    // 40 bytes before the reason, 19 times 11 bytes, 3 bytes, and 3 bytes for the "…".
    let words = "[censored] ".repeat(19);
    assert_eq!(
        sends(core.handle(submit("Steve"), later)),
        [Action::SendInGame(format!("g kick {STEVE} {words}[ce…"))]
    );
}

pub(super) fn steve_a_member() -> Vec<Event> {
    members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line(""),
        line("                             -- Officer --"),
        line(""),
        line("                             -- Member --"),
        members_page::listed("[VIP] Steve ●  ", &[true]),
    ])
}

// The login's member list in the format of the captured /g online, with only the bridge
// account.
fn core_with_member_list() -> (Core, Instant) {
    let (mut core, now) = connected_core_with(settings().with_sync_nicknames(true));
    for text in ONLINE_LIST {
        core.handle(line(text), now);
    }
    (core, now)
}

pub(super) fn officer(control: &str, values: &[&str], token: &str) -> Event {
    let control = format!("cfg:{PANEL}:{control}");
    member_press(&control, values, &[OFFICER_ROLE], false, token)
}

pub(super) fn open_page(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(
        member_press("open:bans", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    )
}

pub(super) fn press_interaction(token: &str) -> Interaction {
    Interaction {
        id: NonZeroU64::new(901).unwrap(),
        token: token.into(),
    }
}

fn panel_text(panel: &Panel) -> String {
    let texts: Vec<&str> = panel
        .blocks
        .iter()
        .filter_map(|block| match block {
            Block::Text(text) | Block::Section { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    texts.join("\n")
}

fn edited(actions: &[Action]) -> &Panel {
    actions
        .iter()
        .find_map(|action| match action {
            Action::EditPanel { panel, .. } => Some(panel),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no edited panel: {actions:?}"))
}

fn form_field(label: &str, max_length: u16, required: bool) -> FormField {
    FormField {
        label: label.into(),
        value: String::new(),
        long: false,
        max_length,
        required,
    }
}

#[test]
fn a_ban_from_the_page_of_a_player_outside_the_guild_asks_nothing() {
    let (mut core, now) = core_with_member_list();
    assert!(panel_text(panel_of(&open_page(&mut core, now))).contains("No player is banned."));
    assert_eq!(
        core.handle(officer("bans:add", &[], "b1"), now),
        [Action::PanelRespond {
            interaction: press_interaction("b1"),
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:bans:save"),
                title: "Ban a player".into(),
                fields: vec![
                    form_field("Player", 36, true),
                    form_field("Reason", 100, true),
                    form_field("Duration, such as 30d. Empty for forever", 32, false),
                ],
            },
        }]
    );
    assert_eq!(
        core.handle(officer("bans:save", &["Steve", "spam", "30d"], "f1"), now),
        [
            Action::Respond {
                interaction: press_interaction("f1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
    // 30 days after 1_700_000_002.
    let actions = core.handle(steve(), now);
    assert_eq!(
        actions[..4],
        [
            steve_stored(),
            Action::EditResponse {
                interaction: press_interaction("f1"),
                card: answer(
                    "Ban",
                    "Banned **Steve** until <t:1702592002:f>. Reason: spam",
                    GREEN
                )
            },
            Action::Save(Part::Bans(vec![ban("spam", Some(wall(2_592_002)))])),
            ban_audit("spam", "<t:1702592002:f>"),
        ]
    );
    assert!(
        panel_text(edited(&actions))
            .contains("**Steve** · ends <t:1702592002:R>\n-# spam · by <@7> <t:1700000002:R>")
    );
}

fn unban_audit() -> Action {
    let facts = [("Player", "Steve"), ("By", "<@7>")];
    entry("Ban lifted", "", GREEN, Some(STEVE), &facts)
}

#[test]
fn an_officer_lifts_a_ban_on_the_page_or_with_unban() {
    let (mut core, now) = core_with_member_list();
    core.handle(officer_slash("ban", &["Steve", "spam"], "t1"), now);
    core.handle(steve(), now);
    open_page(&mut core, now);
    let actions = core.handle(officer(&format!("bans:remove:{STEVE}"), &[], "b1"), now);
    assert_eq!(
        actions[1..],
        [Action::Save(Part::Bans(vec![])), unban_audit()]
    );
    assert!(panel_text(panel_of(&actions)).contains("No player is banned."));
    // Mojang's answer for Steve is still known, so the second ban needs no fetch.
    core.handle(officer_slash("ban", &["Steve", "spam"], "t2"), now);
    let actions = core.handle(officer_slash("unban", &["steve"], "t3"), now);
    assert_eq!(
        actions[..4],
        [
            deferred_privately("t3"),
            result(
                slash_interaction("t3"),
                "Unban",
                "Lifted the ban of **Steve**.",
                GREEN
            ),
            Action::Save(Part::Bans(vec![])),
            unban_audit(),
        ]
    );
    assert_eq!(
        core.handle(officer_slash("unban", &["steve"], "t4"), now),
        [
            deferred_privately("t4"),
            result(
                slash_interaction("t4"),
                "Unban",
                "Steve is not banned.",
                RED
            ),
        ]
    );
}

#[test]
fn a_ban_needs_a_known_player_and_a_valid_duration() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(officer_slash("ban", &["Steve", "spam", "30x"], "t1"), now),
        [refused(
            "Ban",
            "Write the duration as numbers and units, for example 30m, 1h30m, 2 weeks, or 1 month."
        )]
    );
    core.handle(
        officer_slash("ban", &["NoSuchPlayer123", "spam"], "t2"),
        now,
    );
    let unknown = include_str!("fixtures/mojang_unknown.json");
    let fetch = Fetch::UuidOfName("nosuchplayer123".into());
    let reply = "No player is named NoSuchPlayer123.";
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [
            result(slash_interaction("t2"), "Ban", reply, RED),
            entry(
                "Ban",
                reply,
                RED,
                None,
                &[
                    ("Player", "NoSuchPlayer123"),
                    ("By", "<@7>"),
                    ("Reason", "spam")
                ]
            ),
        ]
    );
    // A banned member is kicked with the reason, which must fit into the kick.
    let long = "a".repeat(250);
    assert_eq!(
        core.handle(officer_slash("ban", &["Steve", &long], "t1"), now),
        [refused("Ban", "The reason is too long.")]
    );
}

#[test]
fn a_member_refused_a_ban_leaves_an_audit_entry() {
    let (mut core, now) = ready_core();
    let mut attempt = officer_slash("ban", &["Steve", "spam"], "t1");
    if let Event::SlashCommand(slash) = &mut attempt {
        slash.roles.clear();
    }
    let text = "Only officers can use /ban.";
    assert_eq!(
        core.handle(attempt, now),
        [
            Action::Respond {
                interaction: slash_interaction("t1"),
                response: Response::PrivateCard(refused_card("Only officers can use `/ban`.")),
            },
            audit("Ban", "/ban Steve spam", text, RED),
        ]
    );
}

pub(super) fn core_with_ban(ban: Ban) -> (Core, Instant) {
    let (mut core, now) = connected_core_with((
        settings().with_lookups(false),
        Kept {
            bans: vec![ban],
            ..Kept::default()
        },
    ));
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    (core, now)
}

// The audit entry of the kick of Steve, banned for griefing, after he joined.
pub(super) fn banned_kick_audit(reply: &str, color: u32, at: u64) -> Action {
    let title = if color == GREEN {
        "Member kicked"
    } else {
        "Kick"
    };
    let facts = [("Player", "Steve"), ("Reason", "Banned: griefing")];
    entry_at(title, reply, color, Some(STEVE), &facts, at)
}

#[test]
fn a_timed_ban_ends_with_one_audit_entry() {
    let (mut core, now) = core_with_member_list();
    core.handle(officer_slash("ban", &["Steve", "spam", "1h"], "t1"), now);
    core.handle(steve(), now);
    let ended = |at| {
        vec![
            Action::Save(Part::Bans(vec![])),
            entry_at(
                "Ban ended",
                "",
                YELLOW,
                Some(STEVE),
                &[("Player", "Steve"), ("Reason", "spam")],
                at,
            ),
        ]
    };
    // Saves the time that the bridge was alive, which the next 5 minutes don't save again.
    core.handle(Event::Tick, now + Duration::from_secs(3598));
    let mut actions = Vec::new();
    for second in [3599, 3600, 3601] {
        actions.extend(without_sends(
            core.handle(Event::Tick, now + Duration::from_secs(second)),
        ));
    }
    assert_eq!(actions, ended(3602));
    // A ban that ended while the bridge was off ends at the start.
    let mut core = core_from(Kept {
        bans: vec![ban("spam", Some(wall(0) - Duration::from_secs(1)))],
        player_names: vec![PlayerName {
            uuid: STEVE,
            name: "Steve".into(),
            at: wall(0),
        }],
        ..Kept::default()
    });
    let mut ended = ended(0);
    ended.push(Action::Save(Part::Downtimes(vec![Downtime {
        since: wall(0),
        until: None,
        clean_stop: false,
    }])));
    assert_eq!(core.handle(Event::Tick, Instant::now()), ended);
}

#[test]
fn an_officer_role_without_ban_and_unban_cannot_use_them_on_the_page() {
    let (mut core, now) = connected_core_with((
        settings(),
        Kept {
            bans: vec![ban("spam", None)],
            role_permissions: vec![RolePermissions {
                role: NonZeroU64::new(OFFICER_ROLE).unwrap(),
                commands: Vec::new(),
                turned_off: vec!["ban".into(), "unban".into()],
                rank_ceiling: None,
            }],
            ..Kept::default()
        },
    ));
    open_page(&mut core, now);
    let refusal = |token: &str, text: &str| {
        vec![Action::Respond {
            interaction: press_interaction(token),
            response: Response::PrivateCard(refused_card(text)),
        }]
    };
    let lifted = core.handle(officer(&format!("bans:remove:{STEVE}"), &[], "b1"), now);
    assert_eq!(lifted, refusal("b1", "Your roles can't use `/unban`."));
    let banned = core.handle(officer("bans:save", &["Alex", "spam", ""], "f1"), now);
    assert_eq!(
        banned[..1],
        refusal("f1", "Your roles can't use `/ban`.")[..]
    );
}
