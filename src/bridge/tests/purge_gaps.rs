// The purge and the times in which the bridge can't see the guild.

use super::members_page::{feed, four_members};
use super::motd::after;
use super::other_guild::press;
use super::other_guild_logins::CONFIRM_KEPT;
use super::purge::{admin_opens, listed_without_key, review, stay};
use super::stop_alerts::saved_downtimes;
use super::*;

const DAY: u64 = 86_400;

// The purge lists who is away for more than 14 days. At the start, Alex was last seen 5 days ago,
// and Bob 15 days ago. Steve is online.
fn alex_and_bob() -> (Settings, Kept) {
    let start = 1_700_000_000;
    let rows = [
        (ALEX, "Alex", start - 5 * DAY),
        (BOB, "Bob", start - 15 * DAY),
        (STEVE, "Steve", start - 5 * DAY),
    ];
    (stay(Some(14), None), seen_members(&rows))
}

// The time at which the bridge asks for the member list after the event.
fn list_asked(core: &mut Core, event: Event, now: Instant) -> Instant {
    let mut sent = sends(core.handle(event, now));
    for second in 1..=6 {
        let at = after(now, second);
        if sent.contains(&online_line()) {
            core.handle(line(REPEAT), at);
        }
        if sent.contains(&Action::SendInGame("g members".into())) {
            return at;
        }
        sent = sends(core.handle(Event::Tick, at));
    }
    panic!("no read of the member list");
}

// The answer to that read comes at the time returned.
fn list_after(core: &mut Core, event: Event, answer: Vec<Event>, now: Instant) -> Instant {
    let at = list_asked(core, event, now);
    feed(core, answer, at);
    at
}

pub(super) fn reconnected(core: &mut Core, now: Instant) -> Instant {
    list_after(core, Event::Connected(Side::Minecraft), four_members(), now)
}

fn reviewed(core: &mut Core, now: Instant) -> String {
    core.handle(Event::Tick, now);
    admin_opens(core, now);
    let shown = review(core, now);
    let (_, list) = shown.split_once("3 more days.\n").expect("a review");
    list.into()
}

const ONLY_BOB: &str = "**1 member fails the stay conditions.** Check the list first.\n\
    Bob · Member · seen <t:1698704000:R>\n\
    -# 1 member is not on the list yet, because Hybridge couldn't see the guild for part of the time since it last saw them.";

#[test]
fn a_disconnect_of_10_days_does_not_count_as_away() {
    let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let end = after(now, 10 * DAY);
    assert_eq!(reviewed(&mut core, end), ONLY_BOB, "during the gap");
    let back = reconnected(&mut core, end);
    assert_eq!(reviewed(&mut core, back), ONLY_BOB, "after the gap");
}

// Both reasons for a gap overlap here, and the gap from the kick on counts once: Bob stays listed.
#[test]
fn ten_days_outside_the_guild_do_not_count_as_away() {
    let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
    core.handle(line(super::account_leaves::KICKED), now);
    let refusal = || vec![line("You must be in a guild to use this command!")];
    list_after(&mut core, Event::Tick, refusal(), after(now, 8 * DAY));
    let lost = after(now, 9 * DAY);
    core.handle(Event::Disconnected(Side::Minecraft), lost);
    let connected = Event::Connected(Side::Minecraft);
    list_after(&mut core, connected, refusal(), after(lost, 3_600));
    let back = list_after(
        &mut core,
        line(ACCOUNT_JOINED),
        four_members(),
        after(now, 10 * DAY),
    );
    assert_eq!(reviewed(&mut core, back), ONLY_BOB);
}

// The start of a bridge that kept these downtimes, a number of days after the one of
// alex_and_bob.
fn restarted(downtimes: Vec<Downtime>, days: u64) -> (Core, Instant, Vec<Action>) {
    let (settings, kept) = alex_and_bob();
    let settings = settings
        .with_lookups(false)
        .with_wall_start(wall(days * DAY));
    let mut core = core_from((settings, Kept { downtimes, ..kept }));
    let now = Instant::now();
    let mut started = core.handle(Event::Connected(Side::Discord), now);
    started.extend(core.handle(account_login("TIDEWATERRRRRRRR"), now));
    (core, now, started)
}

// The bridge disconnects at the start, stops on day 4, starts again on day 5, and connects on
// day 10.
#[test]
fn a_gap_goes_on_after_a_restart_in_the_middle_of_it() {
    let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let stop = Event::ShuttingDown(StopReason::Sigterm);
    let stopped = core.handle(stop, after(now, 4 * DAY));
    let (mut core, now, _) = restarted(saved_downtimes(stopped), 5);
    let back = reconnected(&mut core, after(now, 5 * DAY));
    assert_eq!(reviewed(&mut core, back), ONLY_BOB);
}

// The bridge was connected at the stop, an hour before the start.
#[test]
fn a_start_whose_login_fails_for_10_days_does_not_count_them_as_away() {
    let open = Downtime {
        since: wall(0) - Duration::from_secs(3_600),
        until: None,
        clean_stop: true,
    };
    let (mut core, now, _) = restarted(vec![open], 0);
    let back = reconnected(&mut core, after(now, 10 * DAY));
    assert_eq!(reviewed(&mut core, back), ONLY_BOB);
}

// The bridge was last alive a day after the disconnect, and the next start comes on day 2.
#[test]
fn a_crash_during_a_gap_alerts_with_the_last_time_alive_and_keeps_the_gap() {
    let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
    core.handle(Event::Disconnected(Side::Minecraft), now);
    let alive = saved_downtimes(core.handle(Event::Tick, after(now, DAY)));
    // The disconnect came 10 seconds after the wall clock of the settings.
    let (gap, open) = (wall(10), wall(10 + DAY));
    assert_eq!(
        alive,
        [
            Downtime {
                since: gap,
                until: Some(open),
                clean_stop: true,
            },
            Downtime {
                since: open,
                until: None,
                clean_stop: false,
            },
        ]
    );
    let (mut core, now, started) = restarted(alive, 2);
    let alert = bridge_alert(
        AlertKind::UnexpectedStop,
        "Restarted unexpectedly",
        RED,
        &[("Last running", "<t:1700086410:f>")],
        2 * DAY,
    );
    assert!(started.contains(&alert), "{started:?}");
    let back = reconnected(&mut core, after(now, 8 * DAY));
    assert_eq!(reviewed(&mut core, back), ONLY_BOB);
}

// A gap of 10 days, and the times at which the bridge last saw Alex. The limit is 14 days without
// the gap, to the second.
#[test]
fn the_days_away_leave_out_the_part_of_a_gap_after_the_last_seen_time() {
    let left = || line("Guild > Alex left.");
    for (seen, days_after_the_gap) in [
        ("a day before the gap", 13),
        ("at its start", 14),
        ("in the gap, before the member list", 14),
        ("at its end", 14),
    ] {
        let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
        let gap = after(now, DAY);
        match seen {
            "a day before the gap" => core.handle(left(), now),
            "at its start" => core.handle(left(), gap),
            _ => vec![],
        };
        core.handle(Event::Disconnected(Side::Minecraft), gap);
        let connected = after(gap, 10 * DAY);
        core.handle(Event::Connected(Side::Minecraft), connected);
        if seen == "in the gap, before the member list" {
            core.handle(left(), connected);
        }
        let end = list_after(&mut core, Event::Tick, four_members(), connected);
        if seen == "at its end" {
            core.handle(left(), end);
        }
        let limit = after(end, days_after_the_gap * DAY);
        let mut lists_alex = |at| reviewed(&mut core, at).contains("Alex · Member");
        assert!(!lists_alex(limit), "{seen}");
        assert!(lists_alex(after(limit, 1)), "{seen}");
    }
}

// The bridge asked for the first list before the account left its guild. The second one lacks a
// member, and Hypixel does not answer the third read.
#[test]
fn a_list_that_does_not_show_the_guild_now_leaves_the_gap_open() {
    let mut cut = four_members();
    cut.retain(|event| !matches!(event, Event::ChatLine(chat) if chat.text.contains("Steve")));
    for (label, answer) in [
        ("asked before the leave", four_members()),
        ("cut", cut),
        ("no answer", vec![]),
    ] {
        let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
        let gap = after(now, 1);
        if label == "asked before the leave" {
            core.handle(Event::Tick, after(now, DAY));
            core.handle(line(super::account_leaves::KICKED), after(now, DAY));
            feed(&mut core, answer, after(now, DAY));
        } else {
            core.handle(Event::Disconnected(Side::Minecraft), gap);
            let connected = Event::Connected(Side::Minecraft);
            list_after(&mut core, connected, answer, after(gap, 60));
            // Without an answer, the purge opens only once an admin confirms the guild.
            core.handle(Event::Tick, after(gap, 120));
            core.handle(press(CONFIRM_KEPT, ADMIN_ROLE), after(gap, 120));
        }
        let later = after(now, 11 * DAY);
        assert_eq!(reviewed(&mut core, later), ONLY_BOB, "{label}");
    }
}

#[test]
fn a_gap_shorter_than_5_minutes_is_not_saved() {
    for (seconds, kept) in [(299, false), (300, true)] {
        let (mut core, now) = listed_without_key(alex_and_bob(), four_members());
        core.handle(Event::Disconnected(Side::Minecraft), now);
        let connected = Event::Connected(Side::Minecraft);
        list_asked(&mut core, connected, after(now, 290));
        feed(&mut core, four_members(), after(now, seconds));
        let stop = Event::ShuttingDown(StopReason::Sigterm);
        let stopped = core.handle(stop, after(now, 360));
        // The disconnect came 10 seconds after the wall clock of the settings.
        let gap = Downtime {
            since: wall(10),
            until: Some(wall(10 + seconds)),
            clean_stop: true,
        };
        let open = Downtime {
            since: wall(370),
            until: None,
            clean_stop: true,
        };
        let expected = if kept { vec![gap, open] } else { vec![open] };
        assert_eq!(saved_downtimes(stopped), expected, "{seconds} seconds");
    }
}

// Bob, the member last seen first, was seen at the end of the kept downtime or a second after it.
#[test]
fn the_end_of_a_gap_removes_the_downtimes_from_before_every_last_seen_time() {
    let bob = 1_700_000_000 - 15 * DAY;
    for (ended, kept) in [(bob, true), (bob - 1, false)] {
        let old = Downtime {
            since: unix_time(ended - DAY),
            until: Some(unix_time(ended)),
            clean_stop: true,
        };
        // A row from earlier than Bob's goes with the first member list, because its player is no
        // member. Until then it keeps the downtime.
        let (settings, mut kept_state) = alex_and_bob();
        kept_state.last_seen.push(Seen {
            uuid: CARL,
            at: unix_time(bob - 5 * DAY),
        });
        kept_state.downtimes = vec![old.clone()];
        let (mut core, now) = listed_without_key((settings, kept_state), four_members());
        core.handle(Event::Disconnected(Side::Minecraft), now);
        let back = reconnected(&mut core, after(now, 60));
        let stop = Event::ShuttingDown(StopReason::Sigterm);
        let saved = saved_downtimes(core.handle(stop, back));
        assert_eq!(saved.contains(&old), kept, "{ended}");
    }
}
