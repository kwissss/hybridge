use super::auto_links::{MOJANG_STEVE, steve_stored};
use super::daily_limits::counted;
use super::join_requests::{JOINED, NOT_BANNED, NOT_LINKED, REQUEST, request_post};
use super::moderation::{
    KICKED, OFFICER, audit, deferred_privately, modal_interaction, officer_slash, press, refused,
    result, submit,
};
use super::panel::{PANEL, input, panel_of};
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
            Action::Fetch(Fetch::UuidOfName("steve".into())),
        ]
    );
    // Without a member list, Steve may still be in the guild.
    assert_eq!(
        core.handle(steve(), now),
        [
            steve_stored(),
            Action::EditResponse {
                token: "t1".into(),
                card: Card {
                    buttons: confirm_buttons(600),
                    ..answer(
                        "Kick",
                        "Banned **Steve**. Reason: griefing\nKick Steve now?",
                        YELLOW
                    )
                }
            },
            Action::Save(Part::Bans(vec![ban("griefing", None)])),
            ban_audit("griefing", "No end"),
            Action::Save(Part::LimitUses(vec![counted(DailyLimit::Ban, 2)])),
        ]
    );
    core.handle(press("confirm:600", "b1"), now);
    assert_eq!(
        core.handle(submit("Steve"), now),
        [
            Action::Respond {
                interaction: modal_interaction(),
                response: Response::UpdateCard(answer("Kick", "Kicking **Steve**…", YELLOW)),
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
fn core_with_member_list() -> (Core, Instant) {
    let (mut core, now) = connected_core_with(settings().with_sync_nicknames(true));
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
    let (mut core, now) = core_with_member_list();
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
                    form_field("Duration, such as 30d. Empty for forever", 32, false),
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
                token: "f1".into(),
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
            result("t3", "Unban", "Lifted the ban of **Steve**.", GREEN),
            Action::Save(Part::Bans(vec![])),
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
    let fetch = Fetch::UuidOfName("nosuchplayer123".into());
    let reply = "No player is named NoSuchPlayer123.";
    assert_eq!(
        core.handle(fetched_with_limit(fetch, 404, unknown, None), now),
        [
            result("t2", "Ban", reply, RED),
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
            refused("Not allowed", text),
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
    core.handle(account_login("KRISTIAAAAAAAAAN"), now);
    (core, now)
}

#[test]
fn a_banned_players_join_request_comes_without_an_accept_button() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    assert_eq!(
        core.handle(line(REQUEST), now),
        [Action::Fetch(Fetch::UuidOfName("steve".into()))]
    );
    assert_eq!(
        untagged(without_saves(core.handle(steve(), now))),
        [known(
            request_post("Steve", &[NOT_LINKED, "⛔ Banned: griefing"], "", false),
            STEVE
        )]
    );
    // Another player's ban changes nothing for Steve.
    let (mut core, now) = core_with_ban(Ban {
        uuid: POLARBLUNK,
        ..ban("griefing", None)
    });
    core.handle(line(REQUEST), now);
    assert_eq!(
        untagged(without_saves(core.handle(steve(), now))),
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
        actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
        "{actions:?}"
    );
    assert_eq!(
        without_saves(core.handle(steve(), now)),
        [
            steve_joined(),
            alert(
                "Steve joined the guild but is banned, so Hybridge kicks them. Reason: griefing",
                RED
            ),
            Action::SendInGame("g kick Steve griefing".into()),
        ]
    );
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
fn the_kick_of_a_banned_player_who_joins_waits_for_its_answer_and_is_audited() {
    let cases = [
        ("kicked", Some(KICKED), banned_kick_audit(KICKED, GREEN, 2)),
        (
            "no answer",
            None,
            banned_kick_audit("Hypixel did not answer.", YELLOW, 12),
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
    assert_eq!(core.handle(Event::Tick, Instant::now()), ended(0));
}

#[test]
fn after_a_kick_refused_for_its_permission_a_banned_player_who_joins_only_alerts() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(line(JOINED), now);
    core.handle(steve(), now);
    // From Hypixel's rejections of a guild command, not captured.
    let refusal = "You do not have permission to kick people from the guild!";
    assert_eq!(
        core.handle(line(refusal), now),
        [banned_kick_audit(refusal, RED, 2)]
    );
    let later = now + Duration::from_secs(60);
    assert_eq!(
        without_saves(core.handle(line(JOINED), later)),
        [
            alert(
                "Steve joined the guild but is banned. Hybridge can't kick them until the bridge account has Kick Members in /g permissions.",
                RED
            ),
            steve_joined(),
        ]
    );
    let opened = core.handle(
        super::panel::input("open:bans", &[], &[ADMIN_ROLE], false, "t1"),
        later,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(
        page.contains(
            "Give the bridge account Kick Members in `/g permissions` to kick banned players."
        ),
        "{page}"
    );
}
