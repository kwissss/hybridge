use super::auto_ranks::{MOJANG_DAVE, joined_days_ago, list_with_dave, members, ranked_list, rule};
use super::game_lines::GUILD_MASTER;
use super::members_page::feed;
use super::panel::member_press;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

// Only Alex is 200 days in the guild.
fn only_alex_has_the_days(rules: Vec<RankRule>) -> (Settings, Kept) {
    let (settings, kept) = on(rules);
    let join_dates = joined_days_ago(&[(ALEX, 231), (BOB, 100), (CARL, 100), (STEVE, 100)]);
    (settings, Kept { join_dates, ..kept })
}

pub(super) fn on(rules: Vec<RankRule>) -> (Settings, Kept) {
    (settings().with_auto_ranks(true), members(rules))
}

// Both connections are up, the bridge account logged in, the member list of the login showed it
// in a guild, and the guild info came. The actions are those of the member list, when the run
// starts.
pub(super) fn logged_in(start: (Settings, Kept)) -> (Core, Instant, Vec<Action>) {
    logged_in_with(start, &GUILD_MASTER, ranked_list())
}

pub(super) fn logged_in_with(
    start: (Settings, Kept),
    permissions: &[&str],
    list: Vec<Event>,
) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(start);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let actions = feed(&mut core, list, now);
    for text in permissions {
        core.handle(line(text), now);
    }
    let later = guild_info_answered(&mut core, now);
    (core, later, actions)
}

// The run read the member list in the game.
pub(super) fn read(core: &mut Core, started: Vec<Action>, now: Instant) -> (Instant, Vec<Action>) {
    read_list(core, started, now, ranked_list())
}

pub(super) fn read_list(
    core: &mut Core,
    started: Vec<Action>,
    now: Instant,
    list: Vec<Event>,
) -> (Instant, Vec<Action>) {
    let mut actions = started;
    actions.extend(core.handle(Event::Tick, now));
    let sent = sends_over_time(core, actions, now);
    assert!(
        sent.contains(&Action::SendInGame("g members".into())),
        "{sent:?}"
    );
    let later = now + Duration::from_secs(6);
    (later, feed(core, list, later))
}

#[test]
fn the_daily_run_promotes_with_setrank_and_audits_each_promotion() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (mut core, now, started) = logged_in(only_alex_has_the_days(rules));
    assert!(started.contains(&Action::Save(Part::LastRankRun(Some(wall(2))))));
    let (later, listed) = read(&mut core, started, now);
    assert_eq!(
        sends_over_time(&mut core, listed, later),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
    let promoted = "[MVP+] Alex was promoted from Member to Elite";
    let replied = core.handle(line(promoted), later + Duration::from_secs(6));
    let audits: Vec<&Action> = replied
        .iter()
        .filter(|action| matches!(action, Action::Audit { .. }))
        .collect();
    let reason = "From Member to Elite, whose rule asks for 200 days in the guild.";
    let facts = [("Player", "Alex"), ("Reason", reason)];
    assert_eq!(
        audits,
        [&entry_at(
            "Member promoted",
            promoted,
            GREEN,
            Some(ALEX),
            &facts,
            16
        )]
    );
    // The run started with the member list, before the guild info.
    let started_at = now - Duration::from_secs(2);
    let next = |core: &mut Core, after: Duration| {
        core.handle(Event::Tick, started_at + after)
            .contains(&Action::Save(Part::LastRankRun(Some(wall(2) + after))))
    };
    assert!(!next(&mut core, DAY - Duration::from_secs(1)));
    assert!(next(&mut core, DAY));
}

#[test]
fn a_promotion_to_a_rank_that_no_game_line_can_name_fails_at_once_and_sends_nothing() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Co-Leader", None, Some(200), None),
    ];
    let list = members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Co-Leader --"),
        members_page::listed("[VIP] Steve ●  ", &[false]),
        line("                             -- Member --"),
        members_page::listed("[MVP+] Alex ●  Bob ●  ", &[false, false]),
    ]);
    let (mut core, now, started) = logged_in(on(rules));
    let (later, ended) = read_list(&mut core, started, now, list);
    let failed = ended.iter().any(|action| {
        matches!(action, Action::Audit { card, .. } if card.sections[0].contains("That is not a valid rank name."))
    });
    assert!(failed, "{ended:?}");
    assert_eq!(sends_over_time(&mut core, ended, later), []);
}

#[test]
fn automatic_ranks_that_are_off_or_only_a_start_never_run() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(1), None, None),
    ];
    let ran = |started: &[Action]| {
        (started.iter()).any(|action| matches!(action, Action::Save(Part::LastRankRun(_))))
    };
    let (_, _, started) = logged_in((settings(), members(rules.clone())));
    assert!(!ran(&started), "{started:?}");
    let (_, _, started) = logged_in(on(vec![rule("Member", None, None, None)]));
    assert!(!ran(&started), "{started:?}");
    let (_, _, started) = logged_in(on(rules));
    assert!(ran(&started), "{started:?}");
}

// Hypixel refuses the guild's commands while the account is in no guild, so the run waits
// for the member list to show the account in a guild.
#[test]
fn the_run_waits_while_the_account_is_outside_a_guild() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
    ];
    let (mut core, now) = connected_core_with(on(rules));
    core.handle(Event::Connected(Side::Discord), now);
    let mut actions = core.handle(account_login("TIDEWATERRRRRRRR"), now);
    actions.extend(core.handle(line("You must be in a guild to use this command!"), now));
    actions.extend(core.handle(Event::Tick, now + DAY));
    let ran = |actions: &[Action]| {
        actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::LastRankRun(_))))
    };
    assert!(!ran(&actions), "{actions:?}");
    let joined = feed(&mut core, ranked_list(), now + DAY);
    assert!(ran(&joined), "{joined:?}");
}

#[test]
fn the_run_skips_the_day_while_a_rank_above_the_start_has_no_condition() {
    let rules = vec![
        rule("Officer", None, None, None),
        rule("Member", None, None, None),
        rule("Elite", None, None, None),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    assert!(started.contains(&Action::Save(Part::LastRankRun(Some(wall(2))))));
    let (later, listed) = read(&mut core, started, now);
    assert!(
        listed.contains(&alert(AlertKind::AutoRanksSkipped,
            "Automatic ranks skipped today's run. Elite needs a condition. Set one on the Automatic ranks page.",
            YELLOW
        )),
        "{listed:?}"
    );
    assert_eq!(sends_over_time(&mut core, listed, later), []);
}

#[test]
fn the_run_waits_for_the_uuid_of_each_member_and_skips_without_one() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let dave = Fetch::UuidOfName("dave".into());
    let found = fetched(dave.clone(), MOJANG_DAVE);
    let no_player = fetched_with_limit(dave, 404, "", None);
    let skipped = alert(
        AlertKind::AutoRanksSkipped,
        "Automatic ranks skipped this run. Hybridge couldn't look up every member. It tries again \
         in an hour.",
        YELLOW,
    );
    for (answer, promoted) in [(found, true), (no_player, false)] {
        let (mut core, now, started) = logged_in(only_alex_has_the_days(rules.clone()));
        let (later, listed) = read_list(&mut core, started, now, list_with_dave());
        assert_eq!(sends_over_time(&mut core, listed, later), []);
        let answered = core.handle(answer, later + Duration::from_secs(6));
        assert_eq!(answered.contains(&skipped), !promoted, "{answered:?}");
        let sent = sends_over_time(&mut core, answered, later + Duration::from_secs(6));
        match promoted {
            true => assert_eq!(sent, [Action::SendInGame("g setrank Alex Elite".into())]),
            false => assert_eq!(sent, []),
        }
    }
}

#[test]
fn a_run_refused_for_change_ranks_stops_until_checked_again() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, Some(200), None),
    ];
    let (mut core, now, started) = logged_in(only_alex_has_the_days(rules));
    let (later, listed) = read(&mut core, started, now);
    sends_over_time(&mut core, listed, later);
    // From Hypixel's rejections of a guild command, not captured for /g setrank.
    let refusal = "Your guild rank does not have permission to use this!";
    core.handle(line(refusal), later + Duration::from_secs(6));
    let day = now + DAY;
    let ran = |actions: &[Action]| {
        actions
            .iter()
            .any(|action| matches!(action, Action::Save(Part::LastRankRun(_))))
    };
    assert!(!ran(&core.handle(Event::Tick, day)));
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        day,
    );
    let page = super::panel::text(super::panel::panel_of(&opened));
    assert!(
        page.contains(
            "> ⚠️ **Automatic ranks are off** until the bridge account's rank has Change ranks. The Guild Master can add it to that rank, or a member with Change ranks can move the bridge account to a rank that has it."
        ),
        "{page}"
    );
    let checked = core.handle(
        super::panel::panel_press("check_again:auto_ranks", &[], "b1"),
        day,
    );
    assert!(ran(&checked), "{checked:?}");
}

#[test]
fn confirmed_rules_start_a_run_at_once_while_automatic_ranks_are_on() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
    ];
    let (settings, kept) = on(rules);
    // The last run was an hour before the start.
    let kept = Kept {
        last_rank_run: Some(wall(2) - Duration::from_secs(3_600)),
        ..kept
    };
    let (mut core, now, started) = logged_in((settings, kept));
    let ran = |action: &Action| matches!(action, Action::Save(Part::LastRankRun(_)));
    assert!(!started.iter().any(ran), "{started:?}");
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let (later, _) = read(&mut core, opened, now);
    core.handle(
        super::panel::panel_press(
            "auto_ranks:conditions:Elite",
            &["40000", "off", "off"],
            "b0",
        ),
        later,
    );
    core.handle(
        super::panel::panel_press("auto_ranks:save", &[], "b1"),
        later,
    );
    let confirmed = core.handle(
        super::panel::panel_press("auto_ranks:confirm", &[], "b2"),
        later,
    );
    assert!(
        confirmed.contains(&Action::Save(Part::LastRankRun(Some(wall(10))))),
        "{confirmed:?}"
    );
}

fn list_of_members(names: &str) -> Vec<Event> {
    let online = vec![false; names.matches('●').count()];
    members_page::list_of(vec![
        line("                             -- Guild Master --"),
        members_page::listed("[VIP+] TIDEWATERRRRRRRR ●  ", &[true]),
        line("                             -- Elite --"),
        members_page::listed("[MVP] Carl ●  ", &[false]),
        line("                             -- Member --"),
        members_page::listed(names, &online),
    ])
}

// The bridge does not see the member come back, so the stored join date is of the time before.
#[test]
fn the_days_before_a_leave_do_not_count_for_a_member_who_came_back_unseen() {
    let both = || list_of_members("[MVP+] Alex ●  Bob ●  ");
    let only_bob = || list_of_members("Bob ●  ");
    let left = vec![
        line("[MVP+] Alex left the guild!"),
        fetched(
            Fetch::UuidOfName("alex".into()),
            &format!(r#"{{"id":"{ALEX}","name":"Alex"}}"#),
        ),
    ];
    let promoted = Action::SendInGame("g setrank Alex Elite".into());
    for (name, lines, list, expected) in [
        ("never left", vec![], both(), vec![promoted]),
        ("a line showed the leave", left, only_bob(), vec![]),
        ("a list showed the leave", vec![], only_bob(), vec![]),
    ] {
        let (settings, kept) = only_alex_has_the_days(vec![
            rule("Member", None, None, None),
            rule("Elite", None, Some(200), None),
        ]);
        let last_rank_run = Some(wall(0));
        let start = (
            settings,
            Kept {
                last_rank_run,
                ..kept
            },
        );
        let (mut core, now, _) = logged_in_with(start, &GUILD_MASTER, both());
        let mut saved = feed(&mut core, lines, now);
        let refresh = now + Duration::from_secs(6 * 3_600);
        let asked = core.handle(Event::Tick, refresh);
        let (_, listed) = read_list(&mut core, asked, refresh, list);
        saved.extend(listed);
        let dates = saved.iter().find_map(|action| match action {
            Action::Save(Part::JoinDates(dates)) => Some(dates),
            _ => None,
        });
        assert_eq!(dates.is_some(), expected.is_empty(), "{name}");
        assert!(
            dates.is_none_or(|dates| dates.iter().all(|date| date.uuid != ALEX)
                && dates.iter().any(|date| date.uuid == BOB)),
            "{name}: {dates:?}"
        );
        let due = now + DAY;
        let started = core.handle(Event::Tick, due);
        let (later, ran) = read_list(&mut core, started, due, both());
        assert_eq!(sends_over_time(&mut core, ran, later), expected, "{name}");
    }
}
