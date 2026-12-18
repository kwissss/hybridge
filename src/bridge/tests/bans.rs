use super::auto_links::{MOJANG_STEVE, STEVE};
use super::daily_limits::counted;
use super::join_requests::{JOINED, NOT_BANNED, NOT_LINKED, REQUEST, request_post};
use super::moderation::{
    KICKED, OFFICER, deferred_privately, modal_interaction, officer_slash, press, refused, result,
    submit,
};
use super::panel::{PANEL, input, panel_of};
use super::*;

pub(super) fn steve() -> Event {
    fetched(Fetch::Uuid("steve".into()), MOJANG_STEVE)
}

pub(super) fn ban(reason: &str, until: Option<SystemTime>) -> Ban {
    Ban {
        uuid: STEVE.into(),
        player: "Steve".into(),
        reason: reason.into(),
        officer: OFFICER,
        at: wall(2),
        until,
    }
}

fn ban_audit(reason: &str, ends: &str) -> Action {
    Action::Audit {
        channel: Some(LOG_CHANNEL),
        embed: Embed {
            fields: vec![
                ("Member".into(), "<@7>".into()),
                ("Player".into(), "Steve".into()),
                ("Reason".into(), reason.into()),
                ("Ends".into(), ends.into()),
            ],
            ..answer("Ban", "", GREEN)
        },
    }
}

fn confirm_buttons(id: u64) -> Vec<Button> {
    vec![
        Button {
            id: format!("confirm:{id}"),
            label: "Confirm",
            danger: true,
        },
        Button {
            id: format!("cancel:{id}"),
            label: "Cancel",
            danger: false,
        },
    ]
}

#[test]
fn a_ban_with_slash_asks_to_kick_with_the_name_check() {
    let (mut core, now) = ready_core();
    assert_eq!(
        core.handle(officer_slash("ban", &["steve", "griefing"], "t1"), now),
        [
            deferred_privately("t1"),
            Action::Fetch(Fetch::Uuid("steve".into())),
        ]
    );
    // Without a member list, Steve may still be in the guild.
    assert_eq!(
        without_saved_names(core.handle(steve(), now)),
        [
            Action::EditButtons {
                token: "t1".into(),
                embed: answer(
                    "Kick",
                    "Banned **Steve**. Reason: griefing\nKick Steve now?",
                    YELLOW
                ),
                buttons: confirm_buttons(600),
            },
            Action::SaveBans(vec![ban("griefing", None)]),
            ban_audit("griefing", "No end"),
            Action::SaveLimitUses(vec![counted(DailyLimit::Ban, 2)]),
        ]
    );
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        core.handle(submit("Steve"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::Update {
                    embed: answer("Kick", "Kicking **Steve**…", YELLOW),
                },
            },
            Action::SendInGame("g kick Steve griefing".into()),
        ]
    );
    assert_eq!(
        core.handle(line(KICKED), now)[0],
        result("m1", "Kick", KICKED, GREEN)
    );
}

// The member list in the format of the captured /g online, with only the bridge account.
fn core_with_roster() -> (Core, Instant) {
    let (mut core, now) = connected_core_with(Settings {
        roles: RoleSync {
            nicknames: true,
            ..RoleSync::default()
        },
        ..settings()
    });
    assert_eq!(
        sends(core.handle(Event::Tick, now)),
        [Action::SendInGame("g members".into())]
    );
    for text in ONLINE_LIST {
        core.handle(line(text), now);
    }
    (core, now)
}

fn officer(control: &str, values: &[&str], token: &str) -> Event {
    let control = format!("cfg:{PANEL}:{control}");
    input(&control, values, &[OFFICER_ROLE], false, token)
}

fn open_page(core: &mut Core, now: Instant) -> Vec<Action> {
    core.handle(input("open:bans", &[], &[OFFICER_ROLE], false, "t1"), now)
}

fn click_interaction(token: &str) -> Interaction {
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
    let (mut core, now) = core_with_roster();
    assert!(panel_text(panel_of(&open_page(&mut core, now))).contains("No player is banned."));
    assert_eq!(
        core.handle(officer("bans:add", &[], "b1"), now),
        [Action::PanelRespond {
            interaction: click_interaction("b1"),
            response: PanelResponse::Form {
                id: format!("cfg:{PANEL}:bans:save"),
                title: "Ban a player".into(),
                fields: vec![
                    form_field("Player", 16, true),
                    form_field("Reason", 100, true),
                    form_field("Duration, such as 30d. Empty for no end", 32, false),
                ],
            },
        }]
    );
    assert_eq!(
        core.handle(officer("bans:save", &["Steve", "spam", "30d"], "f1"), now),
        [
            Action::Respond {
                interaction: click_interaction("f1"),
                response: Response::Deferred { ephemeral: true },
            },
            Action::Fetch(Fetch::Uuid("steve".into())),
        ]
    );
    // 30 days after 1_700_000_002.
    let actions = without_saved_names(core.handle(steve(), now));
    assert_eq!(
        actions[..3],
        [
            Action::EditResponse {
                token: "f1".into(),
                embed: answer(
                    "Ban",
                    "Banned **Steve** until <t:1702592002:f>. Reason: spam",
                    GREEN
                ),
            },
            Action::SaveBans(vec![ban("spam", Some(wall(2_592_002)))]),
            ban_audit("spam", "<t:1702592002:f>"),
        ]
    );
    assert!(
        panel_text(edited(&actions))
            .contains("**Steve** · ends <t:1702592002:R>\n-# spam · by <@7> <t:1700000002:R>")
    );
}

fn unban_audit() -> Action {
    Action::Audit {
        channel: Some(LOG_CHANNEL),
        embed: Embed {
            fields: vec![
                ("Member".into(), "<@7>".into()),
                ("Player".into(), "Steve".into()),
            ],
            ..answer("Unban", "", GREEN)
        },
    }
}

#[test]
fn an_officer_lifts_a_ban_on_the_page_or_with_unban() {
    let (mut core, now) = core_with_roster();
    core.handle(officer_slash("ban", &["Steve", "spam"], "t1"), now);
    core.handle(steve(), now);
    open_page(&mut core, now);
    let actions = core.handle(officer(&format!("bans:remove:{STEVE}"), &[], "b1"), now);
    assert_eq!(actions[1..], [Action::SaveBans(vec![]), unban_audit()]);
    assert!(panel_text(panel_of(&actions)).contains("No player is banned."));
    // Mojang's answer for Steve is still known, so the second ban needs no fetch.
    core.handle(officer_slash("ban", &["Steve", "spam"], "t2"), now);
    let actions = core.handle(officer_slash("unban", &["steve"], "t3"), now);
    assert_eq!(
        actions[..4],
        [
            deferred_privately("t3"),
            result("t3", "Unban", "Lifted the ban of **Steve**.", GREEN),
            Action::SaveBans(vec![]),
            unban_audit(),
        ]
    );
    assert_eq!(
        core.handle(officer_slash("unban", &["steve"], "t4"), now),
        [
            deferred_privately("t4"),
            result("t4", "Unban", "Steve is not banned.", RED),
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
    let fetch = Fetch::Uuid("nosuchplayer123".into());
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [result(
            "t2",
            "Ban",
            "No player is named NoSuchPlayer123.",
            RED
        )]
    );
    // A banned member is kicked with the reason, which must fit into the kick.
    let long = "a".repeat(250);
    assert_eq!(
        core.handle(officer_slash("ban", &["Steve", &long], "t1"), now),
        [refused("Ban", "The reason is too long.")]
    );
}

fn core_with_ban(ban: Ban) -> (Core, Instant) {
    let (mut core, now) = connected_core_with(Settings {
        bans: vec![ban],
        lookups: false,
        ..settings()
    });
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(Event::BridgeAccount("KRISTIAAAAAAAAAN".into()), now);
    (core, now)
}

#[test]
fn a_banned_players_join_request_comes_without_an_accept_button() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::Uuid("steve".into()))]
    );
    assert_eq!(
        without_saved_names(core.handle(steve(), now)),
        [known(
            request_post(
                "Steve",
                &[
                    NOT_LINKED,
                    "⛔ Banned, so the request has no Accept button. Reason: griefing"
                ],
                "",
                false
            ),
            STEVE
        )]
    );
    // Another player's ban changes nothing for Steve.
    let (mut core, now) = core_with_ban(Ban {
        uuid: "02dc5178f7ec425484011a57a7442a2f".into(),
        player: "PolarBlunk".into(),
        ..ban("griefing", None)
    });
    core.handle(line(REQUEST), now);
    assert_eq!(
        without_saved_names(core.handle(steve(), now)),
        [known(
            request_post("Steve", &[NOT_LINKED, NOT_BANNED], "", true),
            STEVE
        )]
    );
}

#[test]
fn a_banned_player_who_joins_anyway_is_kicked_with_an_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    let actions = core.handle(line(JOINED), now);
    assert!(
        actions.contains(&Action::Fetch(Fetch::Uuid("steve".into()))),
        "{actions:?}"
    );
    assert_eq!(
        without_saved_names(core.handle(steve(), now)),
        [
            Action::SaveJoinDate(JoinDate {
                uuid: "8667ba71b85a4004af54457a9734eed7".into(),
                joined: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_002),
                celebrated: None,
            }),
            alert(
                "Steve joined the guild but is banned, so Hybridge kicks them. Reason: griefing",
                RED
            ),
            Action::SendInGame("g kick Steve griefing".into()),
        ]
    );
}

// The audit entry of the kick of Steve, banned for griefing, after he joined.
pub(super) fn banned_kick_audit(reply: &str, color: u32) -> Action {
    Action::Audit {
        channel: Some(LOG_CHANNEL),
        embed: Embed {
            fields: vec![
                ("Player".into(), "Steve".into()),
                ("Reason".into(), "Banned: griefing".into()),
                ("Reply".into(), reply.into()),
            ],
            ..answer("Kick", "", color)
        },
    }
}

#[test]
fn the_kick_of_a_banned_player_who_joins_waits_for_its_answer_and_is_audited() {
    let cases = [
        ("kicked", Some(KICKED), banned_kick_audit(KICKED, GREEN)),
        (
            "no answer",
            None,
            banned_kick_audit("Hypixel did not answer.", YELLOW),
        ),
    ];
    for (label, reply, expected) in cases {
        let (mut core, now) = core_with_ban(ban("griefing", None));
        core.handle(line(JOINED), now);
        core.handle(steve(), now);
        let actions = match reply {
            Some(reply) => core.handle(line(reply), now),
            None => core.handle(Event::Tick, now + Duration::from_secs(10)),
        };
        assert!(actions.contains(&expected), "{label}: {actions:?}");
    }
}

#[test]
fn a_timed_ban_ends_with_one_audit_entry() {
    let (mut core, now) = core_with_roster();
    core.handle(officer_slash("ban", &["Steve", "spam", "1h"], "t1"), now);
    core.handle(steve(), now);
    let ended = vec![
        Action::SaveBans(vec![]),
        Action::Audit {
            channel: Some(LOG_CHANNEL),
            embed: answer("Ban", "The ban of Steve ended.", YELLOW),
        },
    ];
    let mut actions = Vec::new();
    for second in [3599, 3600, 3601] {
        actions.extend(without_sends(
            core.handle(Event::Tick, now + Duration::from_secs(second)),
        ));
    }
    assert_eq!(actions, ended);
    // A ban that ended while the bridge was off ends at the start.
    let mut core = Core::new(Settings {
        bans: vec![ban("spam", Some(wall(0) - Duration::from_secs(1)))],
        ..settings()
    });
    assert_eq!(core.handle(Event::Tick, Instant::now()), ended);
}
