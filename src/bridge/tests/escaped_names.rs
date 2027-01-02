// An underscore in a Minecraft name starts italics on Discord, so each name in Discord text shows
// escaped. A webhook's username and a menu option's label are plain text and stay as they are.
use super::account_leaves::outside_with;
use super::bans::{ban, core_with_ban};
use super::discord_inputs::slash_in;
use super::members_page::{edited, list_of, listed};
use super::offers::{OFFER_END, info, queued};
use super::panel::{member_press, panel_of, panel_press, text};
use super::purge::{LONG_AGO, listed_without_key, stay};
use super::waitlist::private;
use super::*;
use crate::bridge::bans::Ban;

fn banned(names: &[&str]) -> Kept {
    let uuid = |n: usize| player_uuid(&format!("{:032x}", n + 1));
    Kept {
        bans: (0..names.len())
            .map(|n| Ban {
                uuid: uuid(n),
                reason: "griefing".into(),
                officer: NonZeroU64::new(7).unwrap(),
                at: wall(0),
                until: None,
                left_to_officer: false,
                accounts: [].into(),
            })
            .collect(),
        player_names: names
            .iter()
            .enumerate()
            .map(|(n, name)| PlayerName {
                uuid: uuid(n),
                name: (*name).into(),
                at: wall(0),
            })
            .collect(),
        ..Kept::default()
    }
}

// The page shows 9 bans and names the rest below them.
#[test]
fn the_bans_page_escapes_the_names() {
    let mut names = vec!["_Steve_K_"; 9];
    names.push("_Alex_");
    let (mut core, now) = ready_core_with(banned(&names));
    let page = core.handle(
        member_press("open:bans", &[], &[OFFICER_ROLE], false, "t1"),
        now,
    );
    let shown = text(panel_of(&page));
    assert!(
        shown.contains("**\\_Steve\\_K\\_** · no end\n-# griefing"),
        "{shown}"
    );
    assert!(
        shown.contains("-# Also banned: \\_Alex\\_. Use /unban to lift these."),
        "{shown}"
    );
}

#[test]
fn the_purge_escapes_the_names_of_its_kicks() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] _Alex_1_ ●  _Bob_2_ ●  ", &[false, false]),
    ]);
    let seen = seen_members(&[(ALEX, "_Alex_1_", LONG_AGO), (BOB, "_Bob_2_", LONG_AGO)]);
    let (mut core, now) = listed_without_key((stay(Some(30), None), seen), list);
    core.handle(panel_press("purge:review", &[], "b1"), now);
    let actions = core.handle(panel_press("purge:kick_count", &["2"], "b2"), now);
    let shown = text(panel_of(&actions));
    assert!(
        shown.ends_with("Kicking **\\_Alex\\_1\\_**… 0 of 2 done."),
        "{shown}"
    );
    sends_over_time(&mut core, actions, now);
    let stopped = core.handle(panel_press("purge:stop", &[], "b3"), now);
    let shown = text(panel_of(&stopped));
    assert!(
        shown.ends_with("Stopping after the kick of **\\_Alex\\_1\\_**…"),
        "{shown}"
    );
    let actions = core.handle(Event::Tick, now + Duration::from_secs(11));
    let shown = edited(&actions);
    assert!(
        shown.ends_with("\n-# Hypixel did not kick \\_Alex\\_1\\_."),
        "{shown}"
    );
}

#[test]
fn the_audit_entry_of_a_purge_kick_escapes_the_reply() {
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[MVP+] _Alex_1_ ●  ", &[false]),
    ]);
    let seen = seen_members(&[(ALEX, "_Alex_1_", LONG_AGO)]);
    let (mut core, now) = listed_without_key((stay(Some(30), None), seen), list);
    core.handle(panel_press("purge:review", &[], "b1"), now);
    let actions = core.handle(panel_press("purge:kick_count", &["1"], "b2"), now);
    sends_over_time(&mut core, actions, now);
    let kicked = "[MVP+] _Alex_1_ was kicked from the guild by [VIP+] TIDEWATERRRRRRRR!";
    let facts = [
        ("Player", "\\_Alex\\_1\\_"),
        ("By", "Purge, started by <@7>"),
        ("Reason", "Did not meet the stay conditions"),
    ];
    let audit = log_entry("👢", "Member kicked", RED, Some(ALEX), &facts, 16);
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(kicked), later);
    assert!(actions.contains(&audit), "{actions:?}");
}

const MOJANG_STEVE_K: &str = r#"{"id":"8667ba71b85a4004af54457a9734eed7","name":"_Steve_K_"}"#;

fn steve_k_found() -> Event {
    fetched(Fetch::UuidOfName("_steve_k_".into()), MOJANG_STEVE_K)
}

#[test]
fn the_kick_of_a_banned_player_who_joins_escapes_the_alert_and_the_audit_entry() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    let actions = core.handle(steve_k_found(), now);
    assert!(
        actions.contains(&banned_alert(
            AlertKind::BannedJoinKicked,
            "\\_Steve\\_K\\_",
            "griefing",
            2
        )),
        "{actions:?}"
    );
    let kicked = "[VIP] _Steve_K_ was kicked from the guild by [MVP+] TIDEWATERRRRRRRR!";
    let facts = [
        ("Player", "\\_Steve\\_K\\_"),
        ("By", "Ban list"),
        ("Reason", "griefing"),
    ];
    let audit = log_entry("👢", "Member kicked", RED, Some(STEVE), &facts, 2);
    let actions = core.handle(line(kicked), now);
    assert!(actions.contains(&audit), "{actions:?}");
}

#[test]
fn a_banned_player_who_joins_while_kicks_are_off_escapes_the_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    feed_online_list(&mut core, now);
    all_permissions(&mut core, now);
    core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    core.handle(steve_k_found(), now);
    let kicked = guild_info_answered(&mut core, now);
    core.handle(Event::Tick, kicked);
    core.handle(
        line("You do not have permission to kick people from the guild!"),
        kicked,
    );
    let actions = core.handle(line("[VIP] _Steve_K_ joined the guild!"), kicked);
    assert!(
        actions.contains(&banned_alert(
            AlertKind::BannedJoinNotKicked,
            "\\_Steve\\_K\\_",
            "griefing",
            4
        )),
        "{actions:?}"
    );
}

#[test]
fn a_join_that_the_ban_check_cannot_check_escapes_the_alert() {
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(line("[VIP] _Steve_K_ joined the guild!"), now);
    let actions = core.handle(no_player("_steve_k_"), now);
    let error = "No player is named \\_Steve\\_K\\_.";
    assert!(
        actions.contains(&unchecked_alert("\\_Steve\\_K\\_", error)),
        "{actions:?}"
    );
}

#[test]
fn the_alert_of_a_reconnect_escapes_the_bridge_accounts_name() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(account_login("_Bridgy_"), now);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(Event::Connected(Side::Minecraft), now);
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let actions = core.handle(Event::Connected(Side::Minecraft), now);
    let connected = bridge_alert(
        AlertKind::Connected,
        "Connected to Hypixel",
        GREEN,
        &[
            ("Account", r"\_Bridgy\_"),
            ("Offline", "<t:1700000000:T> to <t:1700000000:T>"),
        ],
        0,
    );
    assert!(actions.contains(&connected), "{actions:?}");
}

// An error of a library can hold the name of a host or of a file.
#[test]
fn the_alert_about_a_failed_connection_shows_the_error_as_it_is() {
    let error = "no route to *my_proxy_1*";
    let shown = r"no route to \*my\_proxy\_1\*";
    let login = |saved_login| Event::LoginFailed {
        problem: error.into(),
        saved_login,
    };
    let (problem, error_fact) = ("Problem with the bridge", ("Error", shown));
    let to_do = |step| ("What to do", step);
    let wrong_account = "If you used the wrong account, run `/logout` to get a new link.";
    let unread = "If this keeps happening, restore the database from a backup.";
    for (event, header, facts) in [
        (
            Event::ConnectFailed(error.into()),
            "Connection to Hypixel failed",
            vec![error_fact],
        ),
        (login(false), problem, vec![error_fact]),
        (login(true), problem, vec![error_fact, to_do(wrong_account)]),
        (
            Event::TokenUnread(error.into()),
            problem,
            vec![error_fact, to_do(unread)],
        ),
        (Event::Problem(error.into()), problem, vec![error_fact]),
    ] {
        let mut core = core_from(settings());
        let actions = without_saves(core.handle(event, Instant::now()));
        let expected = bridge_alert(AlertKind::Problem, header, RED, &facts, 0);
        assert_eq!(without_tries(actions), [expected]);
    }
}

// Discord takes an address as it is, so an escape in it would show and break the link.
#[test]
fn an_address_in_the_error_of_an_alert_stays_whole() {
    let error = "my_host failed for url (https://login.live.com/oauth20_token.srf): no_route, http://my_host/a_b <_x_> [a_b](https://a_b)";
    let shown = r"my\_host failed for url (https://login.live.com/oauth20_token.srf): no\_route, http://my_host/a_b \<\_x\_> \[a\_b](https://a_b)";
    for event in [
        Event::ConnectFailed(error.into()),
        Event::Problem(error.into()),
    ] {
        let mut core = core_from(settings());
        let actions = core.handle(event, Instant::now());
        let facts = actions.iter().find_map(|action| match action {
            Action::Alert { card, .. } => Some(facts_of(card)),
            _ => None,
        });
        assert_eq!(facts, Some(vec![("Error".into(), shown.into())]));
    }
}

#[test]
fn the_alert_of_an_account_outside_a_guild_has_the_name_to_copy() {
    let mut core = core_from(settings());
    let now = Instant::now();
    core.handle(account_login("some_name_here"), now);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(Event::Connected(Side::Minecraft), now);
    let actions = core.handle(line(account_leaves::LEFT), now);
    let text = "Invite the account in the game.\n```\n/g invite some_name_here\n```";
    assert!(actions.contains(&outside_with(text, 0)), "{actions:?}");
}

// Steve (8), whose name is _Steve_K_, and Alex (9) wait, and the guild has one free slot.
fn steve_k_offered() -> (Core, Instant, Vec<Action>) {
    let (settings, mut kept) = queued(&[8, 9]);
    kept.player_names[0].name = "_Steve_K_".into();
    let (mut core, now) = connected_core_with((settings, kept));
    core.handle(Event::Connected(Side::Discord), now);
    feed_online_list(&mut core, now);
    let dm = offers::feed(&mut core, info("Members: 124/125"), now);
    (core, now, dm)
}

// The reads of the permissions and the guild info go out before the invite, 3 seconds after the
// offer.
fn invite_sent(core: &mut Core, now: Instant) -> Vec<Action> {
    let read = now + Duration::from_secs(1);
    core.handle(Event::Tick, read);
    all_permissions(core, read);
    let info_read = now + Duration::from_secs(2);
    core.handle(Event::Tick, info_read);
    core.handle(guild_info_packet(), info_read);
    sends(core.handle(Event::Tick, now + Duration::from_secs(3)))
}

#[test]
fn a_waitlist_offer_escapes_the_name_in_its_dm_and_audit_entry() {
    let (mut core, now, dm) = steve_k_offered();
    let Action::Post {
        post: Post::Dm { card, .. },
        ..
    } = &dm[0]
    else {
        panic!("no DM: {dm:?}");
    };
    assert_eq!(
        card.sections[1],
        "Hybridge invited **\\_Steve\\_K\\_**. Accept it in the game within 5 minutes of logging in, or run `/guild join Quiet Harbor Lanterns`."
    );
    let text = format!("Offered <@8> (\\_Steve\\_K\\_) a slot until {OFFER_END}.");
    assert_eq!(untagged(dm)[1], offers::audit(&text, GREEN));
    assert_eq!(
        invite_sent(&mut core, now),
        [Action::SendInGame(format!("g invite {STEVE}"))]
    );
}

#[test]
fn a_waitlist_offers_alerts_escape_the_name() {
    let (mut core, now, dm) = steve_k_offered();
    invite_sent(&mut core, now);
    let later = now + Duration::from_secs(3);
    let text = format!(
        "Hybridge couldn't invite \\_Steve\\_K\\_, who keeps their waitlist slot until {OFFER_END}. \\_Steve\\_K\\_ is in another guild. They must leave it first."
    );
    assert_eq!(
        core.handle(line("[VIP] _Steve_K_ is already in another guild!"), later),
        [alert(AlertKind::OfferInviteFailed, &text, RED)]
    );
    let text = format!(
        "Hybridge couldn't DM <@8> about their waitlist offer. Tell them \\_Steve\\_K\\_ has a slot until {OFFER_END}."
    );
    assert_eq!(
        core.handle(posted(&dm, None), later),
        [alert(AlertKind::OfferDmFailed, &text, RED)]
    );
}

#[test]
fn a_waitlist_offers_buttons_escape_the_name() {
    let (mut core, now, _) = steve_k_offered();
    invite_sent(&mut core, now);
    let later = now + Duration::from_secs(3);
    let text = "Hybridge invited \\_Steve\\_K\\_ again. Accept it in the game within 5 minutes of logging in.";
    assert_eq!(
        core.handle(player_links::press("offer:invite", 8), later)[0],
        private(text)
    );
    let ended = "The offer of <@8> (\\_Steve\\_K\\_) ended, because they pressed Later.";
    let actions = core.handle(player_links::press("offer:later", 8), later);
    assert!(
        actions.contains(&offers::audit(ended, YELLOW)),
        "{actions:?}"
    );
}

// A webhook posts as the player under a plain-text username, which shows no markdown.
#[test]
fn a_post_as_the_player_keeps_the_name_plain() {
    let settings = settings().with_chat_look(ChatLook::AsPlayer);
    let mut core = core_from((settings, seen_members(&[(STEVE, "_Steve_K_", 0)])));
    let actions = untagged(relay(&mut core, line("Guild > [VIP] _Steve_K_: hi")));
    let names: Vec<&str> = actions
        .iter()
        .filter_map(|action| match action {
            Action::Post {
                post:
                    Post::Chat(ChatPost {
                        lines: RelayedLines::Player { player, .. },
                        ..
                    }),
                ..
            } => Some(player.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(names, ["_Steve_K_"], "{actions:?}");
}

fn slash_boop(player: &str) -> Event {
    let mut event = slash("boop", 7, "t1");
    if let Event::SlashCommand(slash) = &mut event {
        slash.arguments = vec![player.into()];
    }
    event
}

// The same answer in the game keeps the name as it is.
#[test]
fn a_boops_answer_escapes_the_name_on_discord_only() {
    let booped = "To [MVP+] _Alex_: Boop!";
    let (mut core, now) = ready_core();
    core.handle(slash_boop("_alex_"), now);
    assert_eq!(
        core.handle(line(booped), now + Duration::from_secs(1)),
        [Action::EditResponse {
            interaction: interaction("t1"),
            card: answer("Boop", "Booped \\_Alex\\_.", GREEN),
        }]
    );
    let (mut core, now) = ready_core_with(knows_steve());
    let actions = core.handle(line("Guild > [VIP] Steve [Member]: !boop _alex_"), now);
    sends_over_time(&mut core, actions, now);
    let later = now + Duration::from_secs(6);
    let actions = core.handle(line(booped), later);
    assert_eq!(
        sends_over_time(&mut core, actions, later),
        [gc("Booped _Alex_.")]
    );
}

#[test]
fn a_lookups_failure_escapes_the_name_on_discord_only() {
    let unknown = include_str!("fixtures/mojang_unknown.json");
    let (mut core, now) = ready_core_with(settings().with_coleweight(true));
    let mut actions = core.handle(slash_in(GUILD_CHANNEL, "coleweight", Some("_Nobody_")), now);
    actions.extend(core.handle(
        lookups::answered(lookups::uuid("_nobody_"), 404, unknown),
        now,
    ));
    let text = "No player is named \\_Nobody\\_.";
    assert!(
        actions.contains(&lookups::edited("t1", answer("Coleweight", text, RED))),
        "{actions:?}"
    );
    assert_eq!(
        sends_over_time(&mut core, actions, now),
        [
            gc("Alice: /coleweight _Nobody_"),
            gc("No player is named _Nobody_."),
        ]
    );
}

fn request_from(player: &str) -> Event {
    line(&join_requests::REQUEST.replace("Steve", player))
}

fn request_text(actions: &[Action]) -> String {
    match actions.iter().find_map(|action| match action {
        Action::Post {
            post: Post::Card { card, .. },
            ..
        } => Some(card),
        _ => None,
    }) {
        Some(card) => card.sections.join("\n"),
        None => panic!("no join card: {actions:?}"),
    }
}

#[test]
fn a_join_request_escapes_the_name() {
    let (settings, kept) = waitlist::open_waitlist();
    let (mut core, now) = connected_core_with((
        settings.with_lookups(false),
        Kept {
            waitlist: waitlist::state(&[8], None),
            departures: vec![Departure {
                uuid: STEVE,
                at: wall(0),
                kick: None,
            }],
            ..kept
        },
    ));
    core.handle(request_from("_Steve_K_"), now);
    assert_eq!(
        request_text(&core.handle(steve_k_found(), now)),
        "### [VIP] \\_Steve\\_K\\_ wants to join the guild\n\
         -# Linked to <@8>\n\
         🚪 \\_Steve\\_K\\_ left the guild on <t:1700000000:f>.\n\
         ⏳ \\_Steve\\_K\\_ is number 1 on the waitlist."
    );
    let (mut core, now) = core_with_ban(ban("griefing", None));
    core.handle(request_from("_Nobody_"), now);
    let facts = request_text(&core.handle(no_player("_nobody_"), now));
    assert!(
        facts.contains("⚠️ Couldn't check the bans. No player is named \\_Nobody\\_."),
        "{facts}"
    );
}
