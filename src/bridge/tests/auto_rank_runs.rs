use super::auto_ranks::{MOJANG_DAVE, guild, list_with_dave, members, profile, ranked_list, rule};
use super::members_page::{BRIDGE_ACCOUNT, feed, fetches};
use super::panel::member_press;
use super::*;

const DAY: Duration = Duration::from_secs(86_400);

pub(super) fn on(rules: Vec<RankRule>) -> (Settings, Kept) {
    (settings().with_auto_ranks(true), members(rules))
}

// Both connections are up, the bridge account logged in, the member list of the login showed it
// in a guild, and the guild info came. The actions are those of the member list, when the run
// starts.
pub(super) fn logged_in(start: (Settings, Kept)) -> (Core, Instant, Vec<Action>) {
    let (mut core, now) = connected_core_with(start);
    core.handle(Event::Connected(Side::Discord), now);
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let actions = feed(&mut core, ranked_list(), now);
    all_permissions(&mut core, now);
    let later = guild_info_answered(&mut core, now);
    (core, later, actions)
}

// The run read the guild from the API and the member list in the game.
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
    actions.extend(core.handle(fetched(Fetch::Guild(BRIDGE_ACCOUNT), &guild()), now));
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
        rule("Elite", Some(50_000), Some(200), None),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    assert!(started.contains(&Action::Save(Part::LastRankRun(Some(wall(2))))));
    assert_eq!(fetches(&started), [&Fetch::Guild(BRIDGE_ACCOUNT)]);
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
    let reason = "From Member to Elite, whose rule asks for 50,000 guild experience in 7 days and 200 days in the guild.";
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
fn automatic_ranks_that_are_off_or_only_a_start_never_run() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(1), None, None),
    ];
    let (_, _, started) = logged_in((settings(), members(rules)));
    assert_eq!(fetches(&started), Vec::<&Fetch>::new());
    let (_, _, started) = logged_in(on(vec![rule("Member", None, None, None)]));
    assert_eq!(fetches(&started), Vec::<&Fetch>::new());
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
fn the_run_refreshes_levels_and_skips_the_day_when_hypixel_does_not_answer_for_one() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    let (later, listed) = read(&mut core, started, now);
    let mut asked = fetches(&listed);
    asked.sort_by_key(|fetch| format!("{fetch:?}"));
    assert_eq!(asked, [&Fetch::Profiles(ALEX), &Fetch::Profiles(BOB)]);
    core.handle(
        fetched(Fetch::Profiles(ALEX), &profile(ALEX, 23_456)),
        later,
    );
    let failed = core.handle(
        fetched_with_limit(Fetch::Profiles(BOB), 500, "", None),
        later,
    );
    assert!(
        failed.contains(&alert(
            AlertKind::AutoRanksSkipped,
            "Automatic ranks skipped today's run. Hypixel didn't send every SkyBlock level.",
            YELLOW
        )),
        "{failed:?}"
    );
    assert_eq!(sends_over_time(&mut core, failed, later), []);
}

#[test]
fn a_new_member_gets_a_level_only_while_a_level_rule_runs() {
    let joins = |settings: Settings, rules: Vec<RankRule>| {
        let (mut core, now) = ready_core_with((
            settings,
            Kept {
                last_rank_run: Some(wall(0)),
                ..members(rules)
            },
        ));
        core.handle(line("Dave joined the guild!"), now);
        let found = core.handle(fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE), now);
        found.contains(&Action::Fetch(Fetch::Profiles(DAVE)))
    };
    let level = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let experience = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(1), None, None),
    ];
    assert!(joins(settings().with_auto_ranks(true), level.clone()));
    assert!(!joins(settings().with_auto_ranks(true), experience));
    assert!(!joins(settings(), level));
}

#[test]
fn the_run_waits_for_the_uuid_of_each_member_and_skips_the_day_without_one() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
    ];
    let dave = Fetch::UuidOfName("dave".into());
    let found = fetched(dave.clone(), MOJANG_DAVE);
    let no_player = fetched_with_limit(dave, 404, "", None);
    let skipped = alert(
        AlertKind::AutoRanksSkipped,
        "Automatic ranks skipped today's run. Hybridge couldn't look up every member.",
        YELLOW,
    );
    for (answer, promoted) in [(found, true), (no_player, false)] {
        let (mut core, now, started) = logged_in(on(rules.clone()));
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
fn the_run_uses_guild_data_from_the_last_hour_without_a_new_read() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
    ];
    let (settings, kept) = on(rules);
    // The run is due 10 minutes after the start.
    let kept = Kept {
        last_rank_run: Some(wall(602) - DAY),
        ..kept
    };
    let (mut core, now, started) = logged_in((settings, kept));
    assert_eq!(fetches(&started), Vec::<&Fetch>::new());
    let opened = core.handle(
        member_press("open:auto_ranks", &[], &[ADMIN_ROLE], false, "t1"),
        now,
    );
    let (later, _) = read(&mut core, opened, now);
    let due = later + Duration::from_secs(600);
    let run = core.handle(Event::Tick, due);
    assert_eq!(fetches(&run), Vec::<&Fetch>::new());
    assert_eq!(
        sends_over_time(&mut core, run, due),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
}

#[test]
fn a_run_refused_for_change_ranks_stops_until_checked_again() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), Some(200), None),
    ];
    let (mut core, now, started) = logged_in(on(rules));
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
    assert_eq!(fetches(&started), Vec::<&Fetch>::new());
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
