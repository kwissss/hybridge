use super::members_page::{core_with_rows, feed, list_of, listed, steve_offline};
use super::moderation::KICKED;
use super::player_links::MOJANG_STEVE;
use super::*;

fn steve_seen(at: u64) -> Seen {
    Seen {
        uuid: STEVE,
        at: std::time::UNIX_EPOCH + Duration::from_secs(at),
    }
}

fn stored(actions: Vec<Action>) -> Vec<Action> {
    actions
        .into_iter()
        .filter(|action| matches!(action, Action::Save(Part::LastSeen(_))))
        .collect()
}

fn mojang_steve() -> Event {
    fetched(Fetch::UuidOfName("steve".into()), MOJANG_STEVE)
}

fn written(rows: Vec<Seen>) -> Action {
    Action::Save(Part::LastSeen(RowChanges {
        written: rows,
        removed: Vec::new(),
    }))
}

#[test]
fn logins_and_logouts_set_the_last_seen_time_by_uuid() {
    let cases = [
        ("login", "Guild > Steve joined."),
        // The time of the logout is the last time the member was in the game.
        ("logout", "Guild > Steve left."),
    ];
    for (name, text) in cases {
        let (mut core, now) = ready_core();
        let actions = core.handle(line(text), now);
        assert!(
            actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{name}: {actions:?}"
        );
        // The time is the one of the line, not of Mojang's answer.
        let answered = core.handle(mojang_steve(), now + Duration::from_secs(5));
        assert_eq!(
            stored(answered),
            [written(vec![steve_seen(1_700_000_002)])],
            "{name}"
        );
    }
}

#[test]
fn a_chat_line_sets_no_last_seen_time() {
    for text in [
        "Guild > [VIP] Steve [Member]: hi",
        "Officer > [VIP] Steve [Officer]: hi",
    ] {
        let (mut core, now) = connected_core_with(seen_members(&[(STEVE, "Steve", 1_600_000_000)]));
        assert_eq!(stored(core.handle(line(text), now)), [], "{text}");
    }
}

#[test]
fn a_known_uuid_keeps_its_row_under_a_new_name() {
    let (mut core, now) = connected_core_with(seen_members(&[(STEVE, "OldSteve", 1_600_000_000)]));
    core.handle(line("Guild > Steve joined."), now);
    assert_eq!(
        stored(core.handle(mojang_steve(), now)),
        [written(vec![steve_seen(1_700_000_002)])]
    );
}

#[test]
fn the_bridge_account_needs_no_last_seen_time() {
    let (mut core, now) = ready_core();
    let actions = core.handle(line("Guild > [VIP+] TIDEWATERRRRRRRR [GM]: Alice: hi"), now);
    assert!(
        !actions
            .iter()
            .any(|action| matches!(action, Action::Fetch(_))),
        "{actions:?}"
    );
}

#[test]
fn a_member_who_leaves_the_guild_loses_their_row() {
    let cases = [("left", "[VIP] Steve left the guild!"), ("kicked", KICKED)];
    for (name, text) in cases {
        let (mut core, now) = connected_core_with(seen_members(&[(STEVE, "Steve", 1_600_000_000)]));
        // The directory names Steve, so the leave needs no Mojang request.
        let actions = core.handle(line(text), now);
        assert!(
            !actions.contains(&Action::Fetch(Fetch::UuidOfName("steve".into()))),
            "{name}"
        );
        assert_eq!(
            stored(actions),
            [Action::Save(Part::LastSeen(RowChanges {
                written: Vec::new(),
                removed: vec![STEVE],
            }))],
            "{name}"
        );
    }
}

#[test]
fn a_login_of_a_player_whom_mojang_cannot_name_sets_no_time() {
    let (mut core, now) = ready_core();
    core.handle(line("Guild > Steve joined."), now);
    assert_eq!(stored(core.handle(no_player("steve"), now)), []);
}

// The member list's read saves once, with the login that came while its names were looked up.
#[test]
fn a_login_during_a_member_list_read_joins_the_read_s_one_save() {
    let (mut core, later) = core_with_rows(&[(ALEX, "Alex", 1_690_000_000)]);
    let list = list_of(vec![
        line("                             -- Guild Master --"),
        listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Member --"),
        listed("[VIP] Steve ●  [MVP+] Alex ●  ", &[true, false]),
    ]);
    assert_eq!(stored(feed(&mut core, list, later)), []);
    assert_eq!(stored(core.handle(line("Guild > Alex joined."), later)), []);
    let at = |uuid| Seen {
        uuid,
        at: std::time::UNIX_EPOCH + Duration::from_secs(1_700_000_008),
    };
    assert_eq!(
        stored(core.handle(mojang_steve(), later)),
        [written(vec![at(STEVE), at(ALEX)])]
    );
}

// A listed name that Mojang gives no player is an old name of a member who renamed, and the guild
// data shows who left.
#[test]
fn a_listed_name_that_no_player_has_keeps_no_row_of_a_member_who_left() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let (mut core, later) = core_with_rows(&[(gone, "Gone", 1_690_000_000)]);
    assert_eq!(stored(feed(&mut core, steve_offline(), later)), []);
    assert_eq!(stored(core.handle(no_player("steve"), later)), []);
    let guild = super::old_name_bridge::guild_of(&[super::members_page::BRIDGE_ACCOUNT, STEVE]);
    assert_eq!(
        stored(super::members_page::card_reads_guild(
            &mut core, guild, later
        )),
        [Action::Save(Part::LastSeen(RowChanges {
            written: Vec::new(),
            removed: vec![gone],
        }))]
    );
}

// The stop comes 2 seconds after the wall clock of the settings, and the next start 14 days
// later. A downtime that ended before Steve was last seen can change no time away, so it goes.
#[test]
fn a_stop_begins_a_downtime_that_the_next_start_ends() {
    let rows = [(STEVE, "Steve", 1_690_000_000)];
    let (mut core, now) = connected_core_with(seen_members(&rows));
    let open = Downtime {
        since: wall(2),
        until: None,
        clean_stop: true,
    };
    let stopped = core.handle(Event::ShuttingDown(StopReason::Sigterm), now);
    assert!(
        stopped.contains(&Action::Save(Part::Downtimes(vec![open.clone()]))),
        "{stopped:?}"
    );
    let start = wall(2 + 14 * 86_400);
    let old = Downtime {
        since: unix_time(1_680_000_000),
        until: Some(unix_time(1_680_100_000)),
        clean_stop: true,
    };
    let mut core = core_from((
        settings().with_wall_start(start),
        Kept {
            downtimes: vec![old, open],
            ..seen_members(&rows)
        },
    ));
    let closed = Downtime {
        since: wall(2),
        until: Some(start),
        clean_stop: true,
    };
    let alive = Downtime {
        since: start,
        until: None,
        clean_stop: false,
    };
    assert_eq!(
        core.handle(Event::Tick, now),
        [Action::Save(Part::Downtimes(vec![closed, alive]))]
    );
}

// A crash or a kill gives no stop, so the running bridge saves every 5 minutes when it was last
// alive, as an open downtime that the next start ends.
#[test]
fn a_running_bridge_saves_when_it_was_last_alive() {
    let rows = [(STEVE, "Steve", 1_690_000_000)];
    let (mut core, now) = connected_core_with(seen_members(&rows));
    let early = now + Duration::from_secs(200);
    assert_eq!(core.handle(Event::Tick, early), []);
    let alive = Downtime {
        since: wall(302),
        until: None,
        clean_stop: false,
    };
    let actions = core.handle(Event::Tick, now + Duration::from_secs(300));
    assert!(
        actions.contains(&Action::Save(Part::Downtimes(vec![alive]))),
        "{actions:?}"
    );
}

// The save of the downtime goes first, before the posts that wait for Discord.
#[test]
fn a_stop_saves_the_downtime_before_its_posts() {
    let rows = [(STEVE, "Steve", 1_690_000_000)];
    let (mut core, now) = connected_core_with(seen_members(&rows));
    core.handle(Event::Connected(Side::Discord), now);
    let stopped = core.handle(Event::ShuttingDown(StopReason::Sigterm), now);
    assert_eq!(
        stopped.first(),
        Some(&Action::Save(Part::Downtimes(vec![Downtime {
            since: wall(2),
            until: None,
            clean_stop: true,
        }]))),
        "{stopped:?}"
    );
}
