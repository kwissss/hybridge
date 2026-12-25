use super::auto_ranks::{MOJANG_DAVE, guild, list_with_dave, members, profile, ranked_list, rule};
use super::game_lines::GUILD_MASTER;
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
fn a_promotion_to_a_rank_that_no_game_line_can_name_fails_at_once_and_sends_nothing() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Co-Leader", Some(50_000), None, None),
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
fn the_run_refreshes_levels_and_skips_when_hypixel_does_not_answer_for_one() {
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
    // The first answer and each of the 3 tries after it fail.
    let mut at = later;
    let mut failed = vec![];
    for wait in [0, 30, 120, 300] {
        at += Duration::from_secs(wait);
        core.handle(Event::Tick, at);
        failed = core.handle(fetched_with_limit(Fetch::Profiles(BOB), 500, "", None), at);
    }
    assert!(
        failed.contains(&alert(
            AlertKind::AutoRanksSkipped,
            "Automatic ranks skipped this run. Hypixel didn't send every SkyBlock level. It tries \
             again in an hour.",
            YELLOW
        )),
        "{failed:?}"
    );
    assert_eq!(sends_over_time(&mut core, failed, at), []);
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
fn the_run_waits_for_the_uuid_of_each_member_and_skips_without_one() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", Some(50_000), None, None),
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

// A level counts for a day from Hypixel's answer, also across a restart.
#[test]
fn levels_kept_across_a_restart_spare_the_run_their_fetches_for_a_day() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let kept_from = |at: SystemTime| {
        let (settings, kept) = on(rules.clone());
        let level = |uuid, level| SkyBlockLevel { uuid, level, at };
        let skyblock_levels = vec![level(ALEX, 234), level(BOB, 12)];
        (
            settings,
            Kept {
                skyblock_levels,
                ..kept
            },
        )
    };
    let (mut core, now, started) = logged_in(kept_from(wall(2) - DAY + Duration::from_secs(60)));
    let (later, listed) = read(&mut core, started, now);
    assert_eq!(fetches(&listed), Vec::<&Fetch>::new());
    assert_eq!(
        sends_over_time(&mut core, listed, later),
        [Action::SendInGame("g setrank Alex Elite".into())]
    );
    let (mut core, now, started) = logged_in(kept_from(wall(2) - DAY));
    let (_, listed) = read(&mut core, started, now);
    let mut asked = fetches(&listed);
    asked.sort_by_key(|fetch| format!("{fetch:?}"));
    assert_eq!(asked, [&Fetch::Profiles(ALEX), &Fetch::Profiles(BOB)]);
}

#[test]
fn each_level_from_hypixel_saves_its_row_and_a_failed_answer_saves_none() {
    let rules = vec![
        rule("Member", None, None, None),
        rule("Elite", None, None, Some(200)),
    ];
    let (mut core, now, started) = logged_in(on(rules));
    let (later, _) = read(&mut core, started, now);
    let answered = core.handle(
        fetched(Fetch::Profiles(ALEX), &profile(ALEX, 23_456)),
        later,
    );
    let saved = |uuid, level| {
        Action::Save(Part::SkyBlockLevels(RowChanges {
            written: vec![SkyBlockLevel {
                uuid,
                level,
                at: wall(10),
            }],
            removed: vec![],
        }))
    };
    assert!(answered.contains(&saved(ALEX, 234)), "{answered:?}");
    let failed = core.handle(
        fetched_with_limit(Fetch::Profiles(BOB), 500, "", None),
        later,
    );
    let saves = |actions: &[Action]| {
        actions
            .iter()
            .filter(|action| matches!(action, Action::Save(Part::SkyBlockLevels(_))))
            .count()
    };
    assert_eq!(saves(&failed), 0, "{failed:?}");
}

fn forgotten(actions: &[Action]) -> Vec<&Action> {
    actions
        .iter()
        .filter(|action| matches!(action, Action::Save(Part::SkyBlockLevels(_))))
        .collect()
}

fn removed(uuid: PlayerUuid) -> Action {
    Action::Save(Part::SkyBlockLevels(RowChanges {
        written: vec![],
        removed: vec![uuid],
    }))
}

#[test]
fn a_member_who_leaves_the_guild_loses_their_level() {
    let cases = [
        ("left", "[MVP+] Alex left the guild!"),
        (
            "kicked",
            "[MVP+] Alex was kicked from the guild by [VIP] Steve!",
        ),
    ];
    for (name, text) in cases {
        let level = |uuid| SkyBlockLevel {
            uuid,
            level: 234,
            at: wall(0),
        };
        let kept = Kept {
            skyblock_levels: vec![level(ALEX), level(BOB)],
            ..members(vec![])
        };
        let (mut core, now) = connected_core_with((settings(), kept));
        let left = core.handle(line(text), now);
        assert_eq!(forgotten(&left), [&removed(ALEX)], "{name}");
    }
}

#[test]
fn a_member_list_without_a_member_forgets_their_level() {
    let gone = player_uuid("0123456789abcdef0123456789abcdef");
    let start = || {
        let (settings, kept) = on(vec![]);
        let level = |uuid| SkyBlockLevel {
            uuid,
            level: 234,
            at: wall(0),
        };
        let skyblock_levels = vec![level(ALEX), level(gone)];
        (
            settings,
            Kept {
                skyblock_levels,
                ..kept
            },
        )
    };
    let (_, _, listed) = logged_in(start());
    assert_eq!(forgotten(&listed), [&removed(gone)]);
    // A pending name may be the member's new name, so the level stays until its lookup.
    let (mut core, now) = connected_core_with(start());
    core.handle(account_login("TIDEWATERRRRRRRR"), now);
    let listed = feed(&mut core, list_with_dave(), now);
    assert_eq!(forgotten(&listed), Vec::<&Action>::new());
    let found = core.handle(fetched(Fetch::UuidOfName("dave".into()), MOJANG_DAVE), now);
    assert_eq!(forgotten(&found), [&removed(gone)]);
}
