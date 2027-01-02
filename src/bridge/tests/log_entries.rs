// The form of the entries and alerts about players and commands in the log channel.
use super::approvals::{press_by, with_approval};
use super::bans::{ban, steve};
use super::head_emojis::{head, listed, uploaded};
use super::join_requests::JOINED;
use super::members_page::{feed, list_of};
use super::moderation::{MUTED, officer_slash, press, submit};
use super::rank_limits::slash_as;
use super::*;

const UPLOADED: u64 = 5001;

fn entries(actions: Vec<Action>) -> Vec<Action> {
    (actions.into_iter())
        .filter(|action| matches!(action, Action::Audit { .. } | Action::Alert { .. }))
        .collect()
}

// The entry after Hypixel answered the officer's command.
fn answered(command: &str, arguments: &[&str], reply: &str) -> Vec<Action> {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let started = core.handle(officer_slash(command, arguments, "t1"), now);
    assert_eq!(entries(started), [], "{command}");
    entries(core.handle(line(reply), now))
}

#[test]
fn a_command_that_worked_has_a_header_and_facts_of_its_own() {
    let player = ("Player", "Steve");
    let by = ("By", "<@7>");
    let until = ("Until", "<t:1700003603:f>");
    let (member, officer) = (("Before", "Member"), ("After", "Officer"));
    let (was_officer, now_member) = (("Before", "Officer"), ("After", "Member"));
    type Case<'a> = (
        &'a str,
        &'a [&'a str],
        &'a str,
        (&'a str, &'a str, u32, Option<PlayerUuid>),
        &'a [(&'a str, &'a str)],
    );
    let cases: [Case; 9] = [
        (
            "mute",
            &["Steve", "1h"],
            MUTED,
            ("🗨️", "Member muted", RED, Some(STEVE)),
            &[player, by, until],
        ),
        (
            "unmute",
            &["Steve"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] Steve",
            ("🗨️", "Member unmuted", GREEN, Some(STEVE)),
            &[player, by],
        ),
        (
            "captured: mute everyone",
            &["everyone", "1h"],
            "[MVP+] TIDEWATERRRRRRRR has muted the guild chat for 1h",
            ("🗨️", "Guild chat muted", RED, None),
            &[by, until],
        ),
        (
            "captured: unmute everyone",
            &["everyone"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted the guild chat!",
            ("🗨️", "Guild chat unmuted", GREEN, None),
            &[by],
        ),
        (
            "promote",
            &["Steve"],
            "[VIP] Steve was promoted from Member to Officer",
            ("📈", "Member promoted", GREEN, Some(STEVE)),
            &[player, member, officer, by],
        ),
        (
            "demote",
            &["Steve"],
            "[VIP] Steve was demoted from Officer to Member",
            ("📈", "Member demoted", RED, Some(STEVE)),
            &[player, was_officer, now_member, by],
        ),
        (
            "setrank",
            &["Steve", "Officer"],
            "[VIP] Steve was promoted from Member to Officer",
            ("📈", "Member promoted", GREEN, Some(STEVE)),
            &[player, member, officer, by],
        ),
        (
            "setrank",
            &["Steve", "Member"],
            "[VIP] Steve was demoted from Officer to Member",
            ("📈", "Member demoted", RED, Some(STEVE)),
            &[player, was_officer, now_member, by],
        ),
        (
            "slow",
            &[],
            "Guild > [MVP+] TIDEWATERRRRRRRR enabled the chat throttle!",
            ("⌨️", "Command run", YELLOW, None),
            &[
                ("Command", "/slow"),
                by,
                (
                    "Answer",
                    "[MVP+] TIDEWATERRRRRRRR enabled the chat throttle!",
                ),
            ],
        ),
    ];
    for (command, arguments, reply, (icon, header, color, uuid), facts) in cases {
        let name = command.trim_start_matches("captured: ");
        let name = name.split(' ').next().unwrap();
        assert_eq!(
            answered(name, arguments, reply),
            [log_entry(icon, header, color, uuid, facts, 3)],
            "{command} {arguments:?}"
        );
    }
}

// Hypixel answers about a player whom the bridge has not seen yet. A rank change always has the
// UUID, because it looks the player up first.
#[test]
fn an_entry_without_a_known_uuid_has_an_icon_and_shows_the_name_as_typed() {
    let player = ("Player", "\\_Steve\\_K\\_");
    let by = ("By", "<@7>");
    type Case<'a> = (
        &'a str,
        &'a [&'a str],
        &'a str,
        (&'a str, &'a str, u32),
        &'a [(&'a str, &'a str)],
    );
    let cases: [Case; 3] = [
        (
            "mute",
            &["_Steve_K_", "1h"],
            "[MVP+] TIDEWATERRRRRRRR has muted [VIP] _Steve_K_ for 1h",
            ("🗨️", "Member muted", RED),
            &[player, by, ("Until", "<t:1700003603:f>")],
        ),
        (
            "unmute",
            &["_Steve_K_"],
            "[MVP+] TIDEWATERRRRRRRR has unmuted [VIP] _Steve_K_",
            ("🗨️", "Member unmuted", GREEN),
            &[player, by],
        ),
        (
            "kick",
            &["_Steve_K_", "*spam*"],
            "[VIP] _Steve_K_ was kicked from the guild by [MVP+] TIDEWATERRRRRRRR!",
            ("👢", "Member kicked", RED),
            &[player, by, ("Reason", "\\*spam\\*")],
        ),
    ];
    for (command, arguments, reply, (icon, header, color), facts) in cases {
        let (mut core, now) = settled_core();
        core.handle(slash_as(command, arguments, &[ADMIN_ROLE]), now);
        if command == "kick" {
            core.handle(press("confirm:600", "b1"), now);
            core.handle(submit("_Steve_K_"), now);
        }
        assert_eq!(
            entries(core.handle(line(reply), now)),
            [log_entry(icon, header, color, None, facts, 3)],
            "{command}"
        );
    }
}

// Hypixel's answer gives two rank names, and a rank name can hold the word between them.
#[test]
fn a_rank_name_with_to_in_it_stays_whole() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    let guild = list_of(vec![
        super::members_page::listed("TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Close to Staff --"),
        super::members_page::listed("Alex ●  ", &[true]),
        line("                             -- Member --"),
        super::members_page::listed("Steve ●  ", &[true]),
    ]);
    feed(&mut core, guild, now);
    core.handle(officer_slash("promote", &["Steve"], "t1"), now);
    let reply = "[VIP] Steve was promoted from Member to Close to Staff";
    let shown = format!("{:?}", entries(core.handle(line(reply), now)));
    assert!(
        shown.contains("**Before** · Member\\n**After** · Close to Staff\\n"),
        "{shown}"
    );
}

#[test]
fn a_command_that_did_not_work_is_refused_with_the_reason_and_the_error_icon() {
    let refusal = "You cannot mute a guild member with a higher guild rank!";
    let mute = || officer_slash("mute", &["Steve", "1h"], "t1");
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(mute(), now);
    assert_eq!(
        entries(core.handle(line(refusal), now)),
        [refusal_at("/mute Steve 1h", refusal, Some(STEVE), 3)]
    );

    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(mute(), now);
    let late = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(
        entries(late),
        [refusal_at(
            "/mute Steve 1h",
            "Hypixel did not answer.",
            Some(STEVE),
            13
        )]
    );

    for (kept, uuid) in [(ranked_kept(), Some(STEVE)), (Kept::default(), None)] {
        let (mut core, now) = ready_core_with(kept);
        core.handle(Event::Disconnected(Side::Minecraft), now);
        assert_eq!(
            entries(core.handle(mute(), now)),
            [refusal_at(
                "/mute Steve 1h",
                "The bridge is not connected to Hypixel.",
                uuid,
                2
            )]
        );
    }
}

// The head is on the way for 3 seconds or doesn't come, and the entry keeps the time of the mute.
#[test]
fn an_entry_that_waits_for_the_head_has_the_time_of_its_event() {
    let facts = [
        ("Player", "Steve"),
        ("By", "<@7>"),
        ("Until", "<t:1700003603:f>"),
    ];
    let head = head(STEVE, UPLOADED);
    for (after, event, before) in [
        (3, uploaded(STEVE, Some(UPLOADED)), head.trim_end()),
        (3, uploaded(STEVE, None), "🗨️"),
        (5, Event::Tick, "🗨️"),
    ] {
        let (mut core, now) = ranked_core_with(ranked_kept());
        core.handle(listed(&[]), now);
        core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now);
        assert_eq!(entries(core.handle(line(MUTED), now)), []);
        let later = now + Duration::from_secs(after);
        assert_eq!(
            entries(core.handle(event, later)),
            [log_entry(
                before,
                "Member muted",
                RED,
                Some(STEVE),
                &facts,
                3
            )]
        );
    }
}

// The limit stops the command before the bridge looks the player up.
#[test]
fn a_command_over_the_limit_has_the_uuid_that_the_bridge_knows() {
    let none = settings().with_mute_limit(Some(0));
    let (mut core, now) = ranked_core_with((none, ranked_kept()));
    let refused = core.handle(officer_slash("mute", &["Steve", "1h"], "t1"), now);
    let text = "You reached your daily limit of 0 mutes. Ask an admin to raise it.";
    assert_eq!(
        entries(refused),
        [
            refusal_at("/mute Steve 1h", text, Some(STEVE), 3),
            limit_alert("/mute Steve 1h", "0 mutes", Some(STEVE), 3),
        ]
    );
}

#[test]
fn a_guild_with_the_name_of_a_player_gets_no_uuid() {
    let (mut core, now) = ranked_core_with(ranked_kept());
    core.handle(slash_as("join", &["Steve"], &[ADMIN_ROLE]), now);
    let late = core.handle(Event::Tick, now + Duration::from_secs(10));
    assert_eq!(
        entries(late),
        [refusal_at(
            "/join Steve",
            "Hypixel did not answer.",
            None,
            13
        )]
    );
}

// The officer's reason is text from outside, in the command and in the reason.
#[test]
fn a_denied_or_expired_request_shows_the_command_and_the_reason_as_typed() {
    let ask = || {
        let (mut core, now) = ranked_core_with((with_approval(), ranked_kept()));
        core.handle(officer_slash("ban", &["Steve", "*spam*"], "t1"), now);
        (core, now)
    };
    let (mut core, now) = ask();
    let denied = core.handle(press_by("deny:600", 9, OFFICER_ROLE, "b9"), now);
    let facts = [
        ("Command", "/ban Steve \\*spam\\*"),
        ("By", "<@7>"),
        ("Denied by", "<@9>"),
        ("Reason", "\\*spam\\*"),
    ];
    assert_eq!(
        entries(denied),
        [log_entry(
            "❌",
            "Request denied",
            RED,
            Some(STEVE),
            &facts,
            3
        )]
    );

    let (mut core, now) = ask();
    let expired = core.handle(Event::Tick, now + Duration::from_secs(24 * 3600));
    let facts = [
        ("Command", "/ban Steve \\*spam\\*"),
        ("By", "<@7>"),
        ("Reason", "Nobody approved it within 24 hours"),
    ];
    assert_eq!(
        entries(expired),
        [log_entry(
            "⌨️",
            "Request expired",
            YELLOW,
            Some(STEVE),
            &facts,
            86_403
        )]
    );
}

#[test]
fn a_ping_of_the_alert_role_keeps_the_dividers_and_stands_after_the_small_line() {
    let kept = Kept {
        bans: vec![ban("*griefing*", None)],
        ..Kept::default()
    };
    let role = NonZeroU64::new(44).unwrap();
    let settings = settings().with_lookups(false).with_alert_role(Some(role));
    let (mut core, now) = settled_core_with((settings, kept));
    core.handle(line(JOINED), now);
    core.handle(steve(), now);
    let refusal = "You do not have permission to kick people from the guild!";
    core.handle(line(refusal), now);
    let later = now + Duration::from_secs(60);
    let alerts = entries(core.handle(line(JOINED), later));
    let [
        Action::Alert {
            role: pinged, card, ..
        },
    ] = &alerts[..]
    else {
        panic!("{alerts:?}");
    };
    assert_eq!(*pinged, Some(role));
    assert!(!card.spaced);
    assert_eq!(card.sections.len(), 3);
    let (small, mention) = card.sections[2].split_once('\n').unwrap();
    assert!(small.starts_with(&format!("-# {STEVE} · <t:")), "{small}");
    assert_eq!(mention, "<@&44>");
}
